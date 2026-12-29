//! Answers on a sheet of glass on the emptiest part of the screen. The app draws them, see `native`.
use crate::native::{Answer, drawing};
use crate::placement::{CELL, NOTCH, ScreenMap};
use crate::panel::{escape_down, monitor_at};
use crate::screenshot::capture_without;
use crate::typography::{inter, measure_text};
use fontdue::Font;
use std::sync::{OnceLock, mpsc};
use std::time::{Duration, Instant};

const TITLE: &str = "Titan Answer";
const SIZE: f32 = 18.;
const LINE: f32 = 25.;
/// Column widths to try. Narrow ones fit beside a page.
const WIDTHS: [f32; 3] = [400., 320., 250.];
const MAX_LINES: usize = 20;
/// Lines set aside while the length of an answer is still unknown, if there is space for them.
const ROOMS: [usize; 2] = [9, 4];
/// Glass on each side of the words, across and down. As in Answer.swift.
const EDGE: (f32, f32) = (16., 12.);
/// Pause between words.
const PACE: Duration = Duration::from_millis(40);

enum Message {
    /// An answer so far. More may follow.
    Part(String),
    /// A whole answer, and how long it stays once written out.
    Whole(String, Duration),
    Clear,
}

/// Long enough to read, including the time to notice it.
pub fn reading_time(text: &str) -> Duration {
    Duration::from_millis((5000 + 380 * text.split_whitespace().count() as u64).clamp(8000, 45_000))
}

/// Writes click-through text word by word on the emptiest part of the main display, moving if that
/// fills up. Finishes an answer started with `stream_caption`. Esc hides it.
pub fn show_caption(text: &str, duration: Duration) {
    send(Message::Whole(text.to_owned(), duration));
}

/// Shows an answer that is still arriving. Pass all of the text so far each time.
pub fn stream_caption(text: &str) {
    send(Message::Part(text.to_owned()));
}

pub fn clear_caption() {
    send(Message::Clear);
}

fn send(message: Message) {
    static CAPTION: OnceLock<mpsc::Sender<Message>> = OnceLock::new();
    let tx = CAPTION.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("buadive-caption".into()).spawn(move || run(rx));
        if let Err(e) = spawned {
            tracing::warn!("Answer text could not start: {e}");
        }
        tx
    });
    let _ = tx.send(message);
}

/// How often the place is checked while text is showing.
const RECHECK: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, PartialEq, Debug)]
struct Spot {
    x: i32,
    y: i32,
    width: f32,
}

struct Shown {
    text: String,
    lines: Vec<String>,
    /// How long it stays once written out. `None` while more text may arrive.
    stay: Option<Duration>,
    /// Words written so far.
    words: usize,
    wrote: Instant,
    /// Lines there is room for.
    room: usize,
    spot: Spot,
    /// A better place seen by the last check. Moving waits for a second one, so a passing change is ignored.
    unsettled: bool,
    checked: Instant,
    end: Option<Instant>,
    /// What is on the screen now.
    drawn: Option<Answer>,
}

impl Shown {
    fn new(text: String, stay: Option<Duration>) -> Option<Self> {
        let (spot, room) = place(&text, stay.is_none(), None)?;
        let now = Instant::now();
        Some(Self {
            lines: wrap(&text, inter(true), spot.width),
            text, spot, stay, room, words: 0, wrote: now, unsettled: false, checked: now, end: None,
            drawn: None,
        })
    }

    fn update(&mut self, text: String, stay: Option<Duration>) {
        let lines = wrap(&text, inter(true), self.spot.width);
        (self.text, self.lines, self.stay, self.end) = (text, lines, stay, None);
        if self.lines.len() > self.room {
            self.room = (self.lines.len() + 2).min(MAX_LINES);
            // It may now reach content below, so look for a better place right away.
            (self.checked, self.unsettled) = (Instant::now() - RECHECK, true);
        }
    }

    /// Looks for a better place and moves there.
    fn check(&mut self) {
        self.checked = Instant::now();
        // Once the answer is complete, only the lines it uses matter.
        let room = if self.stay.is_some() { self.lines.len() } else { self.room };
        let Some((spot, room)) = place(&self.text, self.stay.is_none(), Some((self.spot, room))) else { return };
        let better = spot != self.spot;
        let moves = better && self.unsettled;
        if moves {
            (self.spot, self.room) = (spot, room);
            self.lines = wrap(&self.text, inter(true), spot.width);
        }
        self.unsettled = better && !moves;
    }

    fn total(&self) -> usize {
        self.lines.iter().map(|l| l.split(' ').count()).sum()
    }

    /// The words written so far, in their lines.
    fn answer(&self) -> Answer {
        let mut left = self.words;
        let lines = self.lines.iter().map_while(|line| {
            let words: Vec<_> = line.split(' ').take(left).collect();
            left -= words.len();
            (!words.is_empty()).then(|| words.join(" "))
        });
        Answer { x: self.spot.x, y: self.spot.y, width: self.spot.width, lines: lines.collect() }
    }

    /// The answer, if it is no longer the one on the screen. An error can replace the words already
    /// written, so counting new words is not enough.
    fn news(&mut self) -> Option<&Answer> {
        let answer = self.answer();
        if answer.lines.is_empty() || self.drawn.as_ref() == Some(&answer) { return None; }
        Some(self.drawn.insert(answer))
    }

    /// Writes the next words, faster when many are waiting.
    fn write(&mut self) {
        let waiting = self.total().saturating_sub(self.words);
        if waiting == 0 {
            if self.end.is_none() && let Some(stay) = self.stay {
                self.end = Some(Instant::now() + stay);
            }
            return;
        }
        if self.wrote.elapsed() < PACE {
            return;
        }
        let next = self.words + 1 + waiting / 12;
        (self.words, self.wrote) = (next.min(self.total()), Instant::now());
    }
}

fn screen() -> (i32, i32, i32, i32) {
    monitor_at(0, 0).unwrap_or((0, 0, 1280, 720))
}

fn run(rx: mpsc::Receiver<Message>) {
    let Some(drawing) = drawing() else { return };
    let mut shown: Option<Shown> = None;
    // Esc was pressed while the answer was arriving, so the rest of it stays hidden.
    let mut dismissed = false;
    loop {
        let next = match &shown {
            None => rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
            Some(s) => rx.recv_timeout(Duration::from_millis(if s.words < s.total() { 16 } else { 50 })),
        };
        let (text, stay) = match next {
            // The last word may be cut in half.
            Ok(Message::Part(text)) => (text.rfind(char::is_whitespace).map(|end| text[..end].to_owned()), None),
            Ok(Message::Whole(text, stay)) => (Some(text), Some(stay)),
            Ok(Message::Clear) => {
                if shown.take().is_some() { (drawing.answer)(None); }
                dismissed = false;
                (None, None)
            }
            Err(mpsc::RecvTimeoutError::Timeout) => (None, None),
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };
        if let Some(text) = text {
            if dismissed {
                dismissed = stay.is_none();
            } else {
                match &mut shown {
                    Some(s) if s.stay.is_none() => s.update(text, stay),
                    _ => {
                        if shown.take().is_some() { (drawing.answer)(None); }
                        shown = Shown::new(text, stay);
                    }
                }
            }
        }
        let Some(s) = &mut shown else { continue };
        let over = s.end.is_some_and(|end| Instant::now() >= end);
        if over || (!crate::input::is_synthetic_escape_active() && escape_down()) {
            dismissed = !over && s.stay.is_none();
            (drawing.answer)(None);
            shown = None;
            continue;
        }
        // The user may switch windows or scroll while reading.
        if s.checked.elapsed() >= RECHECK { s.check(); }
        s.write();
        if let Some(answer) = s.news() { (drawing.answer)(Some(answer)); }
    }
}

/// Where the text goes and how many lines there is room for: a blank area, or the least busy one.
/// Text already at `current` stays there unless it covers something and another place is clearly better.
fn place(text: &str, arriving: bool, current: Option<(Spot, usize)>) -> Option<(Spot, usize)> {
    let (left, top, right, bottom) = screen();
    let (cols, rows) = ((right - left) / CELL, (bottom - top) / CELL);
    let map = capture_without(Some(TITLE), (left, top, right - left, bottom - top), cols, rows)
        .ok()
        .and_then(|bgra| ScreenMap::new(&bgra, cols as usize, rows as usize));
    let Some(map) = map else {
        // The screen can't be read.
        return current.or_else(|| {
            let room = wrap(text, inter(true), WIDTHS[0]).len();
            let (w, h) = size(WIDTHS[0], room);
            let (x, y) = (left + (right - left - w as i32) / 2, top + ((bottom - top - h as i32) / 3).max(NOTCH));
            (room > 0).then_some((Spot { x, y, width: WIDTHS[0] }, room))
        });
    };
    pick(&map, text, arriving, current.map(|(s, room)| (Spot { x: s.x - left, y: s.y - top, ..s }, room)))
        .map(|(s, room)| (Spot { x: s.x + left, y: s.y + top, ..s }, room))
}

fn pick(map: &ScreenMap, text: &str, arriving: bool, current: Option<(Spot, usize)>) -> Option<(Spot, usize)> {
    let cells = |width, room| {
        let (w, h) = size(width, room);
        ((w as i32 / CELL + 1) as usize, (h as i32 / CELL + 1) as usize)
    };
    let now = current.and_then(|(s, room)| {
        let (w, h) = cells(s.width, room);
        Some((s, room, map.at((s.x / CELL) as usize, (s.y / CELL) as usize, w, h)?))
    });
    if let Some((s, room, _)) = now.filter(|n| n.2.is_blank()) {
        return Some((s, room));
    }
    // Wide and roomy first; a later shape is used only if it covers clearly less.
    let mut best: Option<(f32, usize, crate::placement::Area)> = None;
    for spare in if arriving { &ROOMS[..] } else { &[0][..] } {
        for width in WIDTHS {
            let lines = wrap(text, inter(true), width).len();
            if lines == 0 { return None; }
            // An answer still arriving keeps some space for its next lines.
            let room = if lines > *spare { lines + if arriving { 2 } else { 0 } } else { *spare };
            let (w, h) = cells(width, room);
            if let Some(area) = map.best(w, h) && best.as_ref().is_none_or(|b| area.beats(&b.2)) {
                best = Some((width, room, area));
            }
        }
    }
    match (best, now) {
        (Some((width, room, area)), now) if now.as_ref().is_none_or(|n| area.beats(&n.2)) => {
            Some((Spot { x: area.x as i32 * CELL, y: area.y as i32 * CELL, width }, room))
        }
        (_, Some((s, room, _))) => Some((s, room)),
        (_, None) => current,
    }
}

#[test]
fn a_narrower_column_is_used_when_only_a_margin_is_blank() {
    let (cols, rows) = (750, 490);
    // Text covers the page except for 320 points on the right.
    let mut bgra = vec![250u8; cols * rows * 4];
    for y in 0..rows {
        for x in (0..cols - 160).step_by(3) {
            if y % 9 < 5 { bgra[(y * cols + x) * 4..][..3].fill(30); }
        }
    }
    let map = ScreenMap::new(&bgra, cols, rows).unwrap();
    let text = "Air molecules scatter short blue wavelengths of sunlight far more than red.";
    for arriving in [false, true] {
        let (spot, room) = pick(&map, text, arriving, None).unwrap();
        assert!(spot.width == 250. && spot.x >= 1180, "{spot:?}");
        assert!(room >= wrap(text, inter(true), spot.width).len());
        assert_eq!(pick(&map, text, arriving, Some((spot, room))), Some((spot, room)), "it stays there");
        // From on top of the page it moves into the margin.
        let over = Spot { x: 300, y: 300, width: 400. };
        assert!(pick(&map, text, arriving, Some((over, 4))).unwrap().0.x >= 1180);
    }
    assert!(pick(&map, "  ", false, None).is_none());
}

fn size(width: f32, lines: usize) -> (f32, f32) {
    (width + EDGE.0 * 2., lines as f32 * LINE + EDGE.1 * 2.)
}

#[cfg(test)]
fn nothing_shown() -> Shown {
    let now = Instant::now();
    Shown {
        text: String::new(), lines: Vec::new(), stay: None, words: 0, wrote: now - PACE, room: 9,
        spot: Spot { x: 10, y: 20, width: WIDTHS[1] }, unsettled: false, checked: now, end: None, drawn: None,
    }
}

#[test]
fn an_error_replaces_the_part_of_the_answer_already_written() {
    let mut shown = nothing_shown();
    assert_eq!(shown.news(), None, "an empty card is never drawn");
    shown.update("one two three four five six".into(), None);
    shown.words = shown.total();
    assert_eq!(shown.news().unwrap().lines, ["one two three four five six"]);
    assert_eq!(shown.news(), None, "nothing new");
    shown.update("Connection lost.".into(), Some(Duration::from_secs(8)));
    shown.write();
    assert_eq!(shown.news().unwrap().lines, ["Connection lost."]);
}

#[test]
fn a_full_card_shows_that_the_answer_goes_on() {
    let mut shown = nothing_shown();
    let line = "word\n";
    shown.update(line.repeat(MAX_LINES), None);
    shown.words = shown.total();
    assert_eq!(shown.news().unwrap().lines.last().unwrap(), "word");
    shown.update(line.repeat(MAX_LINES + 1), None);
    shown.write();
    assert_eq!(shown.news().unwrap().lines.last().unwrap(), "word…");
}

#[test]
fn an_arriving_answer_adds_words_without_moving_written_ones() {
    let text = "Red, green and blue make white light, which is why screens use tiny dots of each.\nPrinters use cyan, magenta and yellow.";
    let now = Instant::now();
    let mut shown = nothing_shown();
    let mut before = Vec::new();
    for (end, _) in text.char_indices().filter(|(_, c)| c.is_whitespace()) {
        shown.update(text[..end].into(), None);
        shown.wrote = now - PACE;
        shown.write();
        assert!(shown.news().is_some());
        let lines = shown.answer().lines;
        for (old, new) in before.iter().zip(&lines) { assert!(new.starts_with(old), "{old:?} -> {new:?}"); }
        assert_eq!(lines.iter().map(|l| l.split(' ').count()).sum::<usize>(), shown.words);
        before = lines;
    }
    shown.write();
    assert!(before.len() > 2 && shown.news().is_none(), "everything that has arrived is written");
    assert!(shown.end.is_none(), "it stays until the rest has arrived");
}

fn wrap(text: &str, font: Option<&Font>, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.replace("**", "").replace('`', "").lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let word = crate::typography::fit(word, SIZE, font, width);
            let longer = if line.is_empty() { word.clone() } else { format!("{line} {word}") };
            if measure_text(&longer, SIZE, font) <= width {
                line = longer;
            } else {
                lines.push(std::mem::replace(&mut line, word));
            }
        }
        if !line.is_empty() { lines.push(line); }
    }
    if lines.len() > MAX_LINES {
        lines.truncate(MAX_LINES);
        if let Some(last) = lines.last_mut() {
            *last = format!("{}…", crate::typography::fit(last, SIZE, font, width - SIZE).trim_end_matches('…'));
        }
    }
    lines
}

#[test]
fn answers_wrap_within_the_width_and_long_ones_end_with_an_ellipsis() {
    let font = inter(true);
    let lines = wrap("The **total** is 42.\n\nIt adds `6` sevens.", font, 400.);
    assert_eq!(lines, ["The total is 42.", "It adds 6 sevens."]);
    let long = wrap(&"several words that need wrapping ".repeat(80), font, 400.);
    assert_eq!(long.len(), MAX_LINES);
    assert!(long.last().unwrap().ends_with('…'));
    assert!(long.iter().all(|l| measure_text(l, SIZE, font) <= 400.));
    assert!(wrap("  ", font, 400.).is_empty());
    assert!(reading_time("42") >= Duration::from_secs(8));
}
