//! Per-user login startup registration (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run` on Windows,
//! a launch agent on macOS).
//! Launches Titan silently into the tray with the Dynamic Notch active (`buadive gui --background`).

use anyhow::{Context, Result};
use std::path::Path;
#[cfg(target_os = "macos")]
use std::path::PathBuf;
#[cfg(windows)]
use windows::core::PCWSTR;
#[cfg(windows)]
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};

#[cfg(windows)]
const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const VALUE_NAME: &str = "Titan";

#[cfg(windows)]
fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Formats the quoted Registry command line launching Titan in background tray + notch mode.
#[allow(dead_code)]
pub fn startup_command(exe: &Path) -> String {
    format!("\"{}\" gui --background", exe.display())
}

#[cfg(target_os = "macos")]
const AGENT_LABEL: &str = "local.buadive.app.login";

#[cfg(target_os = "macos")]
fn agent_file() -> Result<PathBuf> {
    Ok(buadive_core::paths::home_dir()
        .context("Missing home folder")?
        .join("Library/LaunchAgents")
        .join(format!("{AGENT_LABEL}.plist")))
}

/// Opens the bundle as Finder does, so macOS applies the permissions granted to the app.
/// `SMAppService` would register the app itself, but it cannot pass `--background`.
#[cfg(target_os = "macos")]
fn launch_agent(bundle: &Path) -> String {
    let bundle = bundle.to_string_lossy().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key><string>{AGENT_LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>/usr/bin/open</string>
        <string>-g</string>
        <string>{bundle}</string>
        <string>--args</string>
        <string>gui</string>
        <string>--background</string>
    </array>
    <key>RunAtLoad</key><true/>
</dict>
</plist>
"#
    )
}

/// Writes the launch agent for `bundle`, or removes it. macOS reads the folder at the next login.
#[cfg(target_os = "macos")]
fn write_agent(file: &Path, bundle: Option<&Path>) -> Result<()> {
    let Some(bundle) = bundle else {
        return match std::fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(e).with_context(|| format!("Could not remove {}", file.display()))
            }
            _ => Ok(()),
        };
    };
    let folder = file.parent().context("Missing LaunchAgents folder")?;
    std::fs::create_dir_all(folder)
        .and_then(|_| std::fs::write(file, launch_agent(bundle)))
        .with_context(|| format!("Could not write {}", file.display()))
}

/// Enables or disables starting Titan automatically when the current user logs in.
#[cfg(target_os = "macos")]
pub fn set_launch_at_startup(enabled: bool) -> Result<()> {
    let file = agent_file()?;
    if !enabled {
        return write_agent(&file, None);
    }
    let bundle = crate::package::installed_path()
        .ok()
        .context("Only Titan.app can open at login, and this copy runs outside of it")?;
    write_agent(&file, Some(&bundle))
}

#[cfg(target_os = "macos")]
#[allow(dead_code)]
pub fn is_launch_at_startup_enabled() -> bool {
    agent_file().is_ok_and(|file| file.is_file())
}

/// Enables or disables starting Titan automatically when the current Windows user signs in.
#[cfg(windows)]
pub fn set_launch_at_startup(enabled: bool) -> Result<()> {
    let subkey = wide_null(RUN_SUBKEY);
    let name = wide_null(VALUE_NAME);
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
    };
    if status.is_err() {
        anyhow::bail!("Could not open Windows startup registry key ({status:?})");
    }

    let result = if enabled {
        let exe = crate::package::installed_path()
            .ok()
            .filter(|p| p.is_file())
            .or_else(|| std::env::current_exe().ok())
            .context("Could not determine buadive.exe path for startup entry")?;
        let cmd = wide_null(&startup_command(&exe));
        let bytes = unsafe {
            std::slice::from_raw_parts(cmd.as_ptr() as *const u8, cmd.len() * 2)
        };
        let st = unsafe { RegSetValueExW(hkey, PCWSTR(name.as_ptr()), 0, REG_SZ, Some(bytes)) };
        if st.is_err() {
            Err(anyhow::anyhow!("Failed to register startup entry ({st:?})"))
        } else {
            Ok(())
        }
    } else {
        // Ignore ERROR_FILE_NOT_FOUND when disabling an already-absent startup value
        let _ = unsafe { RegDeleteValueW(hkey, PCWSTR(name.as_ptr())) };
        Ok(())
    };

    unsafe {
        let _ = RegCloseKey(hkey);
    }
    result
}

/// Returns `true` when `HKCU\...\Run\Titan` is currently present.
#[cfg(windows)]
#[allow(dead_code)]
pub fn is_launch_at_startup_enabled() -> bool {
    let subkey = wide_null(RUN_SUBKEY);
    let name = wide_null(VALUE_NAME);
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        )
    };
    if status.is_err() {
        return false;
    }
    let mut len = 0u32;
    let present = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(name.as_ptr()),
            None,
            None,
            None,
            Some(&mut len),
        )
        .is_ok()
            && len > 0
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    present
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn login_agent_opens_the_bundle_quietly_and_can_be_removed() -> Result<()> {
        let folder = std::env::temp_dir().join(format!("bua-login-{}", std::process::id()));
        let file = folder.join("LaunchAgents").join("agent.plist");
        write_agent(&file, Some(Path::new("/Applications/Tom & Ann/Titan.app")))?;
        let args = std::process::Command::new("/usr/bin/plutil")
            .args(["-extract", "ProgramArguments", "json", "-o", "-"])
            .arg(&file)
            .output()?;
        let args: Vec<String> = serde_json::from_slice(&args.stdout)?;
        assert_eq!(
            args,
            ["/usr/bin/open", "-g", "/Applications/Tom & Ann/Titan.app", "--args", "gui", "--background"]
        );
        write_agent(&file, None)?;
        assert!(!file.exists());
        write_agent(&file, None)?;
        std::fs::remove_dir_all(folder)?;
        Ok(())
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_copy_outside_the_app_bundle_reports_that_it_cannot_open_at_login() {
        assert!(set_launch_at_startup(true).is_err());
    }

    #[test]
    fn formats_quoted_background_startup_command() {
        let cmd = startup_command(Path::new(r"C:\Users\Ali\AppData\Local\Programs\Titan\buadive.exe"));
        assert_eq!(
            cmd,
            r#""C:\Users\Ali\AppData\Local\Programs\Titan\buadive.exe" gui --background"#
        );
    }
}
