//! The Mac app draws the agent's pointer and the answers on the screen itself, with the system's own
//! glass and springs. It hands over the functions for that before the first one is needed.
use std::sync::OnceLock;

/// An answer as it stands on the screen. Positions are points from the top left of the main display.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Answer {
    pub x: i32,
    pub y: i32,
    pub width: f32,
    /// Only the words written so far.
    pub lines: Vec<String>,
}

/// Every function returns at once and may be called from any thread.
pub struct Drawing {
    /// Goes to a place in some seconds, with a label, and shows a click there if asked to.
    pub glide: fn(x: i32, y: i32, seconds: f64, label: &str, clicks: bool),
    /// Keeps up with a drag.
    pub follow: fn(x: i32, y: i32),
    pub hide: fn(),
    /// `None` takes the answer away.
    pub answer: fn(Option<&Answer>),
}

static DRAWING: OnceLock<Drawing> = OnceLock::new();

/// Only the first call counts.
pub fn draw_with(drawing: Drawing) {
    let _ = DRAWING.set(drawing);
}

pub(crate) fn drawing() -> Option<&'static Drawing> {
    DRAWING.get()
}
