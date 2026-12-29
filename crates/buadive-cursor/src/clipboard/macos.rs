use anyhow::{bail, Context, Result};
use objc2_app_kit::{NSPasteboard, NSPasteboardAccessBehavior};
use std::path::PathBuf;

const PASTE_HELP: &str = "macOS did not let Titan read the clipboard. Allow it in System Settings > Privacy & Security > Paste from Other Apps, then try again.";

const SECRET_HELP: &str = "The clipboard holds a password or something else its app marked as private, so Titan does not read it. The user can still paste it.";

/// Password managers mark what they copy, see nspasteboard.org.
fn is_marked_secret(kinds: &[String]) -> bool {
    kinds.iter().any(|k| ["org.nspasteboard.ConcealedType", "org.nspasteboard.TransientType"].contains(&k.as_str()))
}

/// The setting only exists since macOS 15.4.
pub(super) fn ensure_can_read() -> Result<()> {
    if objc2::available!(macos = 15.4)
        && NSPasteboard::generalPasteboard().accessBehavior() == NSPasteboardAccessBehavior::AlwaysDeny
    {
        bail!(PASTE_HELP);
    }
    let kinds: Vec<String> = NSPasteboard::generalPasteboard()
        .types()
        .map(|types| types.iter().map(|t| t.to_string()).collect())
        .unwrap_or_default();
    if is_marked_secret(&kinds) {
        bail!(SECRET_HELP);
    }
    Ok(())
}

/// After a read that returned nothing. The kinds of content stay listed when the user refuses.
pub(super) fn ensure_was_empty() -> Result<()> {
    let refused = NSPasteboard::generalPasteboard().types().is_some_and(|types| {
        types.iter().any(|t| ["public.utf8-plain-text", "public.tiff", "public.png"].contains(&t.to_string().as_str()))
    });
    if refused {
        bail!(PASTE_HELP);
    }
    Ok(())
}

pub(super) fn write_files(paths: &[PathBuf]) -> Result<()> {
    arboard::Clipboard::new()
        .context("failed to open the clipboard")?
        .set()
        .file_list(paths)
        .context("failed to copy files to the clipboard")
}

#[cfg(test)]
mod tests {
    use super::is_marked_secret;

    #[test]
    fn a_copied_password_is_recognised_by_its_mark() {
        let marked = |kinds: &[&str]| is_marked_secret(&kinds.iter().map(|k| k.to_string()).collect::<Vec<_>>());
        assert!(marked(&["public.utf8-plain-text", "org.nspasteboard.ConcealedType"]));
        assert!(marked(&["org.nspasteboard.TransientType", "public.utf8-plain-text"]));
        assert!(!marked(&["public.utf8-plain-text", "public.html"]));
        assert!(!marked(&[]));
    }
}
