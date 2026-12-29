//! What macOS lets this app do, and where the user changes it.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Permissions {
    pub(super) accessibility: bool,
    pub(super) screen: bool,
    /// `None` until macOS has asked. Before that, System Settings doesn't list the app either.
    pub(super) microphone: Option<bool>,
}

impl Permissions {
    pub(super) fn read() -> Self {
        Self {
            accessibility: buadive_uia::ax::trusted(),
            screen: buadive_cursor::screenshot::can_record_screen(),
            microphone: if buadive_voice::microphone_allowed() {
                Some(true)
            } else {
                buadive_voice::microphone_refused().then_some(false)
            },
        }
    }

    /// Name, what it is for, its page in System Settings, and whether it is allowed.
    pub(super) fn list(&self) -> [(&'static str, &'static str, &'static str, Option<bool>); 3] {
        [
            ("Accessibility", "Read windows, click and type for you.", "Privacy_Accessibility", Some(self.accessibility)),
            ("Screen Recording", "See what is on the screen.", "Privacy_ScreenCapture", Some(self.screen)),
            ("Microphone", "Hear your commands.", "Privacy_Microphone", self.microphone),
        ]
    }

    pub(super) fn missing(&self) -> bool {
        self.list().iter().any(|(.., allowed)| *allowed != Some(true))
    }
}

impl CompanionState {
    pub(super) fn open_privacy_settings(&self, page: &str) {
        let Some(deps) = &self.deps else { return };
        // Only the pages listed above.
        let Some((_, _, page, _)) = self.permissions.list().into_iter().find(|row| row.2 == page) else { return };
        deps.runtime.spawn(async move {
            let url = format!("x-apple.systempreferences:com.apple.preference.security?{page}");
            match tokio::process::Command::new("/usr/bin/open").arg(url).status().await {
                Ok(status) if status.success() => {}
                other => tracing::warn!("System Settings did not open: {other:?}"),
            }
        });
    }
}

pub(super) fn rows(s: &CompanionState, k: &Kit) -> El {
    let mut list = col().w_full().gap(12.);
    for (name, purpose, page, allowed) in s.permissions.list() {
        let state = match allowed {
            Some(true) => pill_badge("Allowed", text_primary()),
            Some(false) => Button::new("Open Settings")
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut CompanionState| s.open_privacy_settings(page))
                .build(k)
                .key(page),
            None => pill_badge("macOS will ask", text_dim()),
        };
        list = list.child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .gap(12.)
                .child(
                    col()
                        .grow(1.)
                        .shrink()
                        .min_w(0.)
                        .gap(2.)
                        .child(text(name).font(inter_style(13., 500.).lh(16.)).color(text_primary()))
                        .child(text(purpose).font(inter_style(11.5, 400.).lh(15.)).color(text_dim())),
                )
                .child(state),
        );
    }
    list.child(field_label(if s.permissions.missing() {
        "Turn on Titan in each list. Reopen the app if a change does not show here."
    } else {
        "Everything Titan needs is allowed."
    }))
}

#[test]
fn a_permission_macos_has_not_asked_for_still_counts_as_missing() {
    let all = Permissions { accessibility: true, screen: true, microphone: Some(true) };
    assert!(!all.missing());
    assert!(Permissions { microphone: None, ..all }.missing());
    assert!(Permissions { screen: false, ..all }.missing());
}
