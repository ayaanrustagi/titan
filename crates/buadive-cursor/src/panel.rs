//! The click-through, always-on-top surface behind the cursor and screen annotations.

#[cfg(windows)]
#[path = "panel/windows.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "panel/macos.rs"]
mod platform;

pub(crate) use platform::*;

/// Windows positions are pixels already.
#[cfg(windows)]
pub(crate) fn main_scale() -> f32 {
    1.
}

#[cfg(windows)]
impl Panel {
    pub fn present_scaled(&self, x: i32, y: i32, pixmap: &tiny_skia::Pixmap, _scale: f32, opacity: f32) {
        self.present(x, y, pixmap, opacity);
    }
}

#[cfg(target_os = "macos")]
pub use platform::{appkit_rect, escape_down, image_from_pixmap, new_panel, note_panel, on_main, show_image};
