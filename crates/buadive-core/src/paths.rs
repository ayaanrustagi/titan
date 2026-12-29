//! Per-user folders. Windows uses its environment variables, macOS uses `~/Library`.
use std::path::PathBuf;

/// Named in the instructions sent to models.
pub const OS: &str = if cfg!(windows) { "Windows" } else { "macOS" };
pub const TRANSCRIBE_LIB: &str = if cfg!(windows) { "transcribe.dll" } else { "libtranscribe.dylib" };
pub const ONNX_LIB: &str = if cfg!(windows) { "onnxruntime.dll" } else { "libonnxruntime.dylib" };

/// Settings, memory, logs and speech models. Not the upstream app's folder, so both can be installed.
pub const APP_DIR: &str = "BUADive-Local";

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

#[cfg(not(windows))]
fn app_support() -> Option<PathBuf> {
    home_dir().map(|h| h.join("Library").join("Application Support"))
}

/// Parent of the settings folder. Settings can hold API keys, so temp is only a last resort.
pub fn config_root() -> PathBuf {
    #[cfg(windows)]
    let root = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let root = app_support();
    root.unwrap_or_else(std::env::temp_dir)
}

/// Parent of large local files such as speech models.
pub fn local_data_root() -> Option<PathBuf> {
    #[cfg(windows)]
    return std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    return app_support();
}

/// Traces and memory hold what the user typed and said, so other accounts must not read them.
#[cfg(unix)]
pub fn secure_app_dir() -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let dir = config_root().join(APP_DIR);
    std::fs::create_dir_all(&dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

#[cfg(all(test, not(windows)))]
#[test]
fn settings_live_in_application_support_not_temp() {
    let home = home_dir().expect("HOME");
    let path = crate::AppConfig::config_path();
    assert!(path.starts_with(home.join("Library/Application Support").join(APP_DIR)));
    assert!(!path.starts_with(std::env::temp_dir()));
    assert_eq!(local_data_root(), Some(home.join("Library/Application Support")));
}
