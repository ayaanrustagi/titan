//! Vorssaint keeps an island of its own around the camera. Titan then leaves it that place and sits
//! beside it. This finds out where its island ends, and what else is in the menu bar.
//!
//! Other apps answer in their own time, so the questions are asked on a thread that nobody waits for.
use buadive_uia::Rect;
use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use objc2_core_foundation::{CFBoolean, CFPreferencesAppSynchronize, CFPreferencesCopyAppValue, CFString};
use objc2_foundation::NSString;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

const VORSSAINT: &str = "com.vorssaint.utils";
/// How often to see whether its island moved.
const CHECK: Duration = Duration::from_millis(100);
/// How often to look for the app itself, and for menus and icons that need the room.
const RESCAN: Duration = Duration::from_millis(1500);
/// Without a camera its island hangs a little below the edge. Its panel under the menu bar starts lower.
const LOWEST_TOP: i32 = 24;
/// It also keeps invisible windows of a point or two.
const SMALLEST: i32 = 12;
/// Titan cannot ask himself without waiting for himself. His menus end near here.
const OWN_MENUS_END: i32 = 400;

/// Its island on one screen. Distances from the middle of the screen's top edge.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Neighbour {
    pub left: f64,
    pub right: f64,
    pub bottom: f64,
    /// How much of the menu bar is free to the left of it.
    pub room: f64,
}

#[derive(Debug, Default, Clone, PartialEq)]
struct Seen {
    windows: Vec<Rect>,
    /// Its own settings say that it has an island, also while nothing of it is drawn.
    has_island: bool,
    /// Counted from the left end, because every screen shows the same menus. `None` if nobody knows.
    menus_end: Option<i32>,
    icons: Vec<Rect>,
}

/// `None` while Vorssaint is not running.
static SEEN: Mutex<Option<Seen>> = Mutex::new(None);
static IS_NEEDED: AtomicBool = AtomicBool::new(false);
static WATCHER: OnceLock<Thread> = OnceLock::new();

/// Calls `moved` whenever Titan may have to move.
pub fn watch(moved: fn()) {
    let started = thread::Builder::new().name("neighbour".into()).spawn(move || {
        let mut watch = Watch::default();
        loop {
            // The thread has no pool of its own.
            let pause = autoreleasepool(|_| watch.look(moved));
            thread::park_timeout(pause);
        }
    });
    match started {
        Ok(watcher) => drop(WATCHER.set(watcher.thread().clone())),
        Err(e) => tracing::warn!("Titan cannot look out for other islands: {e}"),
    }
}

/// Nobody has to look while Titan is not on the screen.
pub fn need(is_needed: bool) {
    if IS_NEEDED.swap(is_needed, Ordering::AcqRel) != is_needed && is_needed {
        if let Some(watcher) = WATCHER.get() {
            watcher.unpark();
        }
    }
}

#[derive(Default)]
struct Watch {
    pid: Option<i32>,
    /// The app that owns the menu bar.
    front: Option<i32>,
    scanned: Option<Instant>,
    seen: Seen,
}

impl Watch {
    /// Returns how long to wait before the next look.
    fn look(&mut self, moved: fn()) -> Duration {
        if !IS_NEEDED.load(Ordering::Acquire) {
            return RESCAN;
        }
        let is_due = self.scanned.is_none_or(|at| at.elapsed() >= RESCAN);
        if is_due {
            self.pid = running();
            self.scanned = Some(Instant::now());
        }
        let Some(pid) = self.pid else {
            tell(None, moved);
            return RESCAN;
        };
        let front = NSWorkspace::sharedWorkspace().menuBarOwningApplication().map(|app| app.processIdentifier());
        if is_due || front != self.front {
            // An app that is too busy to answer still has the menus it had.
            let known = self.seen.menus_end.filter(|_| front == self.front);
            self.seen.menus_end = front.and_then(menus_end).or(known);
            self.seen.icons = buadive_uia::menu_bar_icons();
            self.seen.has_island = has_island();
            self.front = front;
        }
        self.seen.windows = buadive_uia::windows_of(pid);
        tell(Some(&self.seen), moved);
        CHECK
    }
}

fn tell(now: Option<&Seen>, moved: fn()) {
    let has_changed = {
        let mut seen = SEEN.lock();
        let has_changed = seen.as_ref() != now;
        if has_changed {
            tracing::debug!("Other island: {now:?}");
            *seen = now.cloned();
        }
        has_changed
    };
    if has_changed {
        moved();
    }
}

fn running() -> Option<i32> {
    let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(VORSSAINT));
    apps.firstObject().map(|app| app.processIdentifier())
}

fn has_island() -> bool {
    let app = CFString::from_static_str(VORSSAINT);
    CFPreferencesAppSynchronize(&app);
    ["notchEnabled", "featureAvailable.notch"].iter().all(|key| {
        CFPreferencesCopyAppValue(&CFString::from_static_str(key), &app)
            .is_some_and(|value| value.downcast_ref::<CFBoolean>().is_some_and(CFBoolean::as_bool))
    })
}

fn menus_end(pid: i32) -> Option<i32> {
    if pid == std::process::id() as i32 { Some(OWN_MENUS_END) } else { buadive_uia::menus_end(pid) }
}

/// Its island on this screen. `screen` counts from the top left of the main one, and `camera` is the
/// size of the housing.
pub fn on(screen: Rect, camera: (f64, f64)) -> Option<Neighbour> {
    SEEN.lock().as_ref().and_then(|seen| beside(screen, camera, seen))
}

fn beside(screen: Rect, camera: (f64, f64), seen: &Seen) -> Option<Neighbour> {
    let middle = f64::from(screen.left + screen.right) / 2.;
    let island = seen.windows.iter().filter(|rect| is_island(**rect, screen))
        .max_by_key(|rect| rect.width() * rect.height());
    let (left, right, bottom) = match island {
        Some(rect) => (
            f64::from(rect.left) - middle, f64::from(rect.right) - middle, f64::from(rect.bottom - screen.top),
        ),
        // Mission Control or a full-screen app can hide it. It comes back to the camera.
        None if seen.has_island && camera.0 > 0. => (-camera.0 / 2., camera.0 / 2., camera.1),
        None => return None,
    };
    // Its window can be a little narrower than the camera, which nothing may cover either.
    let (left, right) = (left.min(-camera.0 / 2.), right.max(camera.0 / 2.));
    let room = seen.menus_end.map_or(0., |menus_end| {
        // The nearest thing to the left of it. macOS 27 puts icons there when the other side is full.
        let taken = seen.icons.iter().filter(|icon| is_in_bar(**icon, screen)).map(|icon| (icon.left, icon.right))
            .chain([(screen.left, screen.left + menus_end)])
            .filter(|(start, _)| f64::from(*start) - middle < left)
            .map(|(_, end)| f64::from(end) - middle)
            .fold(f64::from(screen.left) - middle, f64::max);
        (left - taken).max(0.)
    });
    Some(Neighbour { left, right, bottom: bottom.max(camera.1), room })
}

fn is_in_bar(icon: Rect, screen: Rect) -> bool {
    icon.left >= screen.left && icon.right <= screen.right && (0..LOWEST_TOP).contains(&(icon.top - screen.top))
}

/// At the top, over the middle, and not something that covers the whole screen.
fn is_island(rect: Rect, screen: Rect) -> bool {
    let middle = (screen.left + screen.right) / 2;
    (0..LOWEST_TOP).contains(&(rect.top - screen.top))
        && rect.left < middle && rect.right > middle
        && rect.height() >= SMALLEST && rect.width() < screen.width() * 9 / 10
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1470, bottom: 956 };
    const CAMERA: (f64, f64) = (179., 32.);

    fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect {
        Rect { left: x, top: y, right: x + width, bottom: y + height }
    }

    /// What Vorssaint 3.4.7 has open: its island, a probe in the corner and its panel under the menu bar.
    fn seen(island: Rect, menus_end: i32) -> Seen {
        let windows = vec![rect(0, 954, 2, 2), rect(688, 28, 358, 426), island];
        Seen { windows, has_island: true, menus_end: Some(menus_end), icons: Vec::new() }
    }

    #[test]
    fn a_resting_island_is_as_wide_as_the_camera() {
        let found = beside(SCREEN, CAMERA, &seen(rect(648, 0, 173, 32), 385));
        assert_eq!(found, Some(Neighbour { left: -89.5, right: 89.5, bottom: 32., room: 260.5 }));
    }

    #[test]
    fn an_open_island_pushes_further_out_and_down() {
        let found = beside(SCREEN, CAMERA, &seen(rect(555, 0, 360, 260), 0)).unwrap();
        assert_eq!((found.left, found.right, found.bottom, found.room), (-180., 180., 260., 555.));
    }

    #[test]
    fn long_menus_leave_no_room() {
        assert_eq!(beside(SCREEN, CAMERA, &seen(rect(590, 0, 290, 32), 640)).unwrap().room, 0.);
    }

    #[test]
    fn menus_that_nobody_could_measure_are_not_covered() {
        let unknown = Seen { menus_end: None, ..seen(rect(648, 0, 173, 32), 0) };
        assert_eq!(beside(SCREEN, CAMERA, &unknown).unwrap().room, 0.);
    }

    #[test]
    fn icons_that_spilled_over_to_the_left_take_room() {
        let room = |icons: &[Rect]| {
            let seen = Seen { icons: icons.to_vec(), ..seen(rect(648, 0, 173, 32), 385) };
            beside(SCREEN, CAMERA, &seen).unwrap().room
        };
        // Right up against it, then with a gap, then only on the far side or on another screen.
        assert_eq!(room(&[rect(520, 0, 30, 32), rect(612, 0, 34, 32)]), 0.);
        assert_eq!(room(&[rect(500, 0, 40, 32)]), 105.5);
        assert_eq!(room(&[rect(850, 0, 30, 32), rect(-500, 0, 30, 32), rect(500, 900, 40, 32)]), 260.5);
    }

    #[test]
    fn other_windows_of_vorssaint_are_no_island() {
        for other in [
            rect(0, 954, 2, 2), rect(688, 28, 358, 426), rect(0, 0, 1470, 956), rect(20, 0, 300, 32), rect(734, 0, 4, 4),
        ] {
            let seen = Seen { windows: vec![other], ..Seen::default() };
            assert_eq!(beside(SCREEN, CAMERA, &seen), None, "{other:?}");
        }
    }

    #[test]
    fn a_hidden_island_keeps_the_camera_even_with_another_window_open() {
        let settings = rect(300, 200, 800, 600);
        for windows in [vec![], vec![settings]] {
            let hidden = Seen { windows, has_island: true, ..Seen::default() };
            let found = beside(SCREEN, CAMERA, &hidden).unwrap();
            assert_eq!((found.left, found.bottom), (-89.5, 32.));
            // Without a camera there is nothing to keep free.
            assert_eq!(beside(SCREEN, (0., 0.), &hidden), None);
            assert_eq!(beside(SCREEN, CAMERA, &Seen { has_island: false, ..hidden }), None);
        }
    }

    #[test]
    fn each_screen_has_its_own_island() {
        let second = rect(-1920, -124, 1920, 1080);
        let first = Seen { windows: vec![rect(648, 0, 173, 32)], ..seen(Rect::default(), 400) };
        let both = Seen { windows: vec![rect(648, 0, 173, 32), rect(-1060, -118, 200, 34)], ..first.clone() };
        let found = beside(second, (0., 0.), &both).unwrap();
        assert_eq!((found.left, found.right, found.bottom, found.room), (-100., 100., 40., 460.));
        assert_eq!(beside(SCREEN, CAMERA, &both).unwrap().left, -89.5);
        assert_eq!(beside(second, (0., 0.), &first), None);
    }
}
