//! What is said out loud, and telling it apart from the user when the microphone hears it.
use buadive_core::VoiceFeedbackMode;
use parking_lot::Mutex;
use std::collections::HashSet;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// The speaker of the app. Both return at once and may be called from any thread.
pub struct Speaker {
    pub say: fn(&str),
    pub quiet: fn(),
}

static SPEAKER: OnceLock<Speaker> = OnceLock::new();

/// Only the first call counts.
pub fn speak_with(speaker: Speaker) {
    let _ = SPEAKER.set(speaker);
}

/// A sentence is recognized a moment after it was heard, so words are compared for a while longer.
const TAIL: Duration = Duration::from_millis(1500);
/// Share of the heard words that must be ours. Speech recognition gets some of them wrong.
const OURS: f32 = 0.7;

#[derive(Debug, Clone)]
struct FeedbackState {
    mode: VoiceFeedbackMode,
    speaking: bool,
    words: HashSet<String>,
    /// Set while speaking too, in case the end of the speech is never reported.
    echo_until: Option<Instant>,
}

/// Speaks answers and keeps the microphone from taking them for commands.
#[derive(Clone)]
pub struct SpeechFeedbackGuard {
    state: Arc<Mutex<FeedbackState>>,
}

impl Default for SpeechFeedbackGuard {
    fn default() -> Self {
        Self::new(VoiceFeedbackMode::Silent)
    }
}

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).map(str::to_lowercase)
}

/// The part of an answer worth saying: no marks, code or addresses, and whole sentences up to a length.
fn speakable(text: &str, most: usize) -> String {
    let mut plain = String::new();
    for (i, part) in text.split("```").enumerate() {
        if i % 2 == 1 { continue; }
        for line in part.lines() {
            let line = line.trim().trim_start_matches(['#', '>', '-', '*', '•', ' ']);
            let kept: Vec<_> = line.split_whitespace().filter(|w| !w.contains("://")).collect();
            if kept.is_empty() { continue; }
            plain.push_str(&kept.join(" ").replace(['*', '`', '|'], ""));
            plain.push_str(if plain.ends_with(['.', '!', '?', ':', ',', ';']) { " " } else { ". " });
        }
    }
    let plain = plain.trim();
    if plain.chars().count() <= most {
        return plain.to_owned();
    }
    let cut: String = plain.chars().take(most).collect();
    let end = cut.rfind(['.', '!', '?']).map(|i| i + 1).or_else(|| cut.rfind(' ')).unwrap_or(cut.len());
    cut[..end].to_owned()
}

impl SpeechFeedbackGuard {
    pub fn new(mode: VoiceFeedbackMode) -> Self {
        Self {
            state: Arc::new(Mutex::new(FeedbackState { mode, speaking: false, words: HashSet::new(), echo_until: None })),
        }
    }

    pub fn mode(&self) -> VoiceFeedbackMode {
        self.state.lock().mode
    }

    pub fn set_mode(&self, mode: VoiceFeedbackMode) {
        self.state.lock().mode = mode;
        if mode == VoiceFeedbackMode::Silent {
            self.stop();
        }
    }

    /// Says an answer, unless speech is off. Returns what is said.
    pub fn say(&self, text: &str) -> Option<String> {
        let spoken = {
            let mut g = self.state.lock();
            let most = match g.mode {
                VoiceFeedbackMode::Silent => return None,
                VoiceFeedbackMode::Brief => 90,
                VoiceFeedbackMode::Conversational => 280,
            };
            let spoken = speakable(text, most);
            if spoken.is_empty() {
                return None;
            }
            // Twice the time a slow voice needs.
            let longest = Duration::from_millis(2000 + 160 * spoken.chars().count() as u64);
            (g.speaking, g.words, g.echo_until) = (true, words(&spoken).collect(), Some(Instant::now() + longest));
            spoken
        };
        if let Some(speaker) = SPEAKER.get() {
            (speaker.say)(&spoken);
        }
        Some(spoken)
    }

    /// The speaker calls this at the end of an answer.
    pub fn finished(&self) {
        let mut g = self.state.lock();
        (g.speaking, g.echo_until) = (false, Some(Instant::now() + TAIL));
    }

    /// Goes quiet, for example because the user started to talk. Returns whether it was speaking.
    pub fn stop(&self) -> bool {
        let was_speaking = std::mem::take(&mut self.state.lock().speaking);
        if was_speaking {
            self.finished();
            if let Some(speaker) = SPEAKER.get() {
                (speaker.quiet)();
            }
        }
        was_speaking
    }

    pub fn is_speaking(&self) -> bool {
        self.state.lock().speaking
    }

    /// Whether the microphone probably heard our own answer. Never true for Stop.
    pub fn is_likely_self_echo(&self, heard: &str, is_stop_command: bool) -> bool {
        let g = self.state.lock();
        if is_stop_command || !g.echo_until.is_some_and(|until| Instant::now() <= until) {
            return false;
        }
        let (mut all, mut ours) = (0, 0);
        for word in words(heard) {
            all += 1;
            ours += usize::from(g.words.contains(&word));
        }
        all > 0 && ours as f32 >= OURS * all as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_own_voice_is_not_a_command() {
        let guard = SpeechFeedbackGuard::default();
        assert!(guard.say("Draft ready").is_none(), "silent");

        guard.set_mode(VoiceFeedbackMode::Conversational);
        assert_eq!(guard.say("Opened YouTube and found Popular").as_deref(), Some("Opened YouTube and found Popular."));
        assert!(guard.is_speaking());
        assert!(guard.is_likely_self_echo("opened youtube", false));
        assert!(guard.is_likely_self_echo("open YouTube and found popular", false), "one word misheard");
        assert!(!guard.is_likely_self_echo("play some music", false), "the user");
        assert!(!guard.is_likely_self_echo("stop", true));

        assert!(guard.stop());
        assert!(!guard.is_speaking() && !guard.stop());
        assert!(guard.is_likely_self_echo("found popular", false), "recognized a moment later");
        assert!(!guard.is_likely_self_echo("play some music", false));
    }

    #[test]
    fn only_plain_words_are_said() {
        assert_eq!(speakable("## Done\n- **12** times 34 is `408`\n- See https://example.com/a", 280), "Done. 12 times 34 is 408. See.");
        assert_eq!(speakable("Run this:\n```\nrm x\n```\nThen wait", 280), "Run this: Then wait.");
        assert_eq!(speakable("One is short. Two is longer.", 20), "One is short.");
        assert_eq!(speakable("```\ncode\n```", 280), "");
    }
}
