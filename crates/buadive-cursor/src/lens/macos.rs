//! Global points are already logical on macOS, so the scale is always 1.
use super::MonitorBinding;
use crate::screenshot;

/// `(left, top, right, bottom)`
pub(super) fn window_rect_of(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    screenshot::window_rect(hwnd).map(|(l, t, w, h)| (l, t, l + w, t + h))
}

pub(super) fn monitor_at(x: i32, y: i32) -> MonitorBinding {
    let (id, rect) = screenshot::display_with_id_at(x, y).unwrap_or((0, (0, 0, 1440, 900)));
    MonitorBinding { monitor_id: id as isize, dpi_x: 96, dpi_y: 96, scale: 1.0, monitor_rect: rect }
}

pub(super) fn resolve_root_hwnd_at(x: i32, y: i32) -> Option<isize> {
    buadive_uia::window_at(x, y).map(|(window, _)| window)
}
