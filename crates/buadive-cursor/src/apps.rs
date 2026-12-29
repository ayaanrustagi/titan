use anyhow::{anyhow, Context, Result};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[cfg(windows)]
#[path = "apps/windows.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "apps/macos.rs"]
mod platform;

use platform::shell_execute;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledApp {
    pub name: String,
    pub launch_target: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    #[serde(default)]
    pub modified_secs: u64,
}

/// Fast in-memory catalog of installed apps.
#[derive(Clone, Default)]
pub struct AppCatalog {
    apps: Arc<RwLock<Vec<InstalledApp>>>,
}

impl AppCatalog {
    pub fn new_indexed() -> Self {
        let catalog = Self::default();
        catalog.refresh_fast();
        #[cfg(windows)]
        platform::index_store_apps(&catalog);
        catalog
    }

    pub fn refresh_fast(&self) {
        let mut map: HashMap<String, InstalledApp> = HashMap::new();

        // 1. Built-in instant Windows apps & aliases
        for &(name, target) in platform::BUILTINS {
            map.insert(
                name.to_ascii_lowercase(),
                InstalledApp {
                    name: name.to_string(),
                    launch_target: target.to_string(),
                    source: "builtin".to_string(),
                },
            );
        }

        // 2. Installed apps
        platform::scan_installed(&mut map);

        let mut list: Vec<InstalledApp> = map.into_values().collect();
        list.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
        *self.apps.write() = list;
    }

    pub fn search(&self, query: Option<&str>, limit: usize) -> Vec<InstalledApp> {
        let guard = self.apps.read();
        let Some(q) = query.map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty()) else {
            return guard.iter().take(limit).cloned().collect();
        };
        let mut scored: Vec<(i32, &InstalledApp)> = guard
            .iter()
            .filter_map(|app| {
                let name_l = app.name.to_ascii_lowercase();
                let target_l = app.launch_target.to_ascii_lowercase();
                let score = if name_l == q {
                    100
                } else if name_l.starts_with(&q) {
                    80
                } else if name_l.contains(&q) {
                    60
                } else if target_l.contains(&q) {
                    40
                } else {
                    return None;
                };
                Some((score, app))
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
        scored.into_iter().take(limit).map(|(_, a)| a.clone()).collect()
    }

    /// Whether `launch_app` would leave this name to macOS, which also finds apps in Downloads and
    /// on disk images.
    pub fn is_unlisted(&self, app_query: &str) -> bool {
        let q = app_query.trim();
        if !cfg!(target_os = "macos") || q.is_empty() || is_self_app_name(q) || opens_directly(q) {
            return false;
        }
        let name = platform::alias(&q.to_ascii_lowercase()).unwrap_or(q);
        let is_listed = || !self.search(Some(name), 1).is_empty();
        if is_listed() {
            return false;
        }
        // It may have been installed since the list was made.
        self.refresh_fast();
        !is_listed()
    }

    /// Resolves a user-friendly app name ("spotify", "vs code", "calc", "chrome") and launches it instantly.
    pub fn launch_app(&self, app_query: &str, args: Option<&str>) -> Result<String> {
        let q = app_query.trim();
        if q.is_empty() {
            return Err(anyhow!("app name is empty"));
        }
        if is_self_app_name(q) {
            return Err(anyhow!(
                "Titan is already running as your overlay agent; do not launch or focus Titan's own window"
            ));
        }

        // Direct path or exe/uri?
        if opens_directly(q) {
            shell_execute(q, args)?;
            return Ok(format!("Launched '{}'", q));
        }

        // Friendly aliases
        let alias = platform::alias(&q.to_ascii_lowercase());
        if let Some(target) = alias {
            if shell_execute(target, args).is_ok() {
                return Ok(format!("Launched '{}' via {}", q, target));
            }
        }

        // Fuzzy lookup in indexed installed apps catalog
        if let Some(best) = self.search(Some(q), 1).into_iter().next() {
            shell_execute(&best.launch_target, args)?;
            return Ok(format!("Launched '{}' ({})", best.name, best.launch_target));
        }

        // Final fallback: let Windows ShellExecute resolve via App Paths / PATH
        shell_execute(q, args)?;
        Ok(format!("Launched '{}'", q))
    }

    pub fn open_url(url: &str) -> Result<String> {
        let normalized = link_to_open(url)?;
        shell_execute(&normalized, None)?;
        Ok(format!("Opened URL {}", normalized))
    }

    /// Launches a fresh incognito / private browser window directly to `url` (Chrome `--incognito`,
    /// Edge `--inprivate`, or Firefox `-private-window`) — ideal for clean sessions or daily web
    /// games already completed in the user's primary browser.
    pub fn open_url_incognito(url: &str) -> Result<String> {
        let normalized = link_to_open(url)?;
        if let Some(label) = platform::open_private(&normalized)? {
            return Ok(format!("Opened {} in {}", normalized, label));
        }
        // A normal window would keep the page in the user's history.
        if cfg!(target_os = "macos") {
            return Err(anyhow!(
                "Did not open {normalized}: a private window needs Chrome, Edge, Brave or Firefox, and none is installed"
            ));
        }
        Self::open_url(&normalized)
    }

    pub fn resolve_known_path(raw: &str) -> PathBuf {
        let trimmed = raw.trim().trim_matches('"');
        let userprofile = home();
        let lower = trimmed.to_ascii_lowercase();
        match lower.as_str() {
            "" | "~" | "home" | "user" => return userprofile.clone(),
            "desktop" => return userprofile.clone().join("Desktop"),
            "downloads" => return userprofile.clone().join("Downloads"),
            "documents" | "docs" => return userprofile.clone().join("Documents"),
            "pictures" | "photos" => return userprofile.clone().join("Pictures"),
            "videos" | "movies" => {
                return userprofile.join(if cfg!(target_os = "macos") { "Movies" } else { "Videos" })
            }
            "music" => return userprofile.clone().join("Music"),
            _ => {}
        }
        if let Some(rest) = trimmed.strip_prefix("~/").or_else(|| trimmed.strip_prefix(r"~\")) {
            return userprofile.clone().join(rest);
        }
        // Expand %USERPROFILE% / %APPDATA% / %LOCALAPPDATA%
        let expanded = trimmed
            .replace("%USERPROFILE%", &userprofile.to_string_lossy())
            .replace(
                "%APPDATA%",
                &std::env::var("APPDATA").unwrap_or_default(),
            )
            .replace(
                "%LOCALAPPDATA%",
                &std::env::var("LOCALAPPDATA").unwrap_or_default(),
            );
        PathBuf::from(expanded)
    }

    pub fn open_path(raw_path: &str) -> Result<String> {
        let resolved = Self::resolve_known_path(raw_path);
        if !resolved.exists() {
            return Err(anyhow!("path does not exist: {}", resolved.display()));
        }
        let s = resolved.to_string_lossy().to_string();
        shell_execute(&s, None)?;
        Ok(format!("Opened path {}", s))
    }

    pub fn list_files(
        raw_path: Option<&str>,
        query: Option<&str>,
        max_results: usize,
    ) -> Result<(PathBuf, Vec<FileEntry>)> {
        let default_newest = raw_path
            .is_some_and(|p| p.trim().eq_ignore_ascii_case("downloads"));
        Self::list_files_sorted(raw_path, query, max_results, default_newest)
    }

    pub fn list_files_sorted(
        raw_path: Option<&str>,
        query: Option<&str>,
        max_results: usize,
        sort_newest: bool,
    ) -> Result<(PathBuf, Vec<FileEntry>)> {
        let root = Self::resolve_known_path(raw_path.unwrap_or("Desktop"));
        if !root.exists() {
            return Err(anyhow!("directory not found: {}", root.display()));
        }
        // A folder that may not be read must not look empty.
        if let Err(e) = std::fs::read_dir(&root) {
            let hint = if cfg!(target_os = "macos") && e.kind() == std::io::ErrorKind::PermissionDenied {
                ". Allow Titan in System Settings > Privacy & Security > Files & Folders"
            } else {
                ""
            };
            return Err(anyhow!("cannot list {}: {e}{hint}", root.display()));
        }
        let q = query.map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty());
        let mut entries = Vec::new();
        let max_depth = if q.is_some() { 3 } else { 1 };
        // Scan up to 240 candidates before sorting by modified_secs so the newest file is NEVER missed!
        let scan_cap = if sort_newest {
            max_results.clamp(1, 80).max(240)
        } else {
            max_results.clamp(1, 80)
        };
        collect_files(&root, 0, max_depth, q.as_deref(), scan_cap, &mut entries);
        if sort_newest {
            entries.sort_by(|a, b| {
                b.modified_secs
                    .cmp(&a.modified_secs)
                    .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
            });
        } else {
            entries.sort_by(|a, b| {
                b.is_dir
                    .cmp(&a.is_dir)
                    .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
            });
        }
        entries.truncate(max_results.clamp(1, 80));
        Ok((root, entries))
    }

    pub fn read_file_preview(raw_path: &str, max_chars: usize) -> Result<String> {
        let resolved = Self::resolve_known_path(raw_path);
        let resolved = std::fs::canonicalize(&resolved)
            .with_context(|| format!("failed to read {}", resolved.display()))?;
        let refused = || anyhow!("{} holds keys or sign-in data, so Titan does not read it", resolved.display());
        if is_secret_file(&resolved) {
            return Err(refused());
        }
        // Devices and pipes never end.
        let is_file = std::fs::metadata(&resolved).is_ok_and(|m| m.is_file());
        anyhow::ensure!(is_file, "{} is not a file", resolved.display());
        let mut bytes = Vec::new();
        std::fs::File::open(&resolved)
            .and_then(|file| file.take(PREVIEW_BYTES).read_to_end(&mut bytes))
            .with_context(|| format!("failed to read {}", resolved.display()))?;
        let text = String::from_utf8_lossy(&bytes);
        let limit = max_chars.clamp(100, 4000);
        let preview: String = text.chars().take(limit).collect();
        if has_private_key(&preview) {
            return Err(refused());
        }
        if preview.len() == text.len() {
            Ok(preview)
        } else {
            Ok(format!("{}\n... [truncated]", preview))
        }
    }
}

/// More than the longest preview, 4000 characters of up to 4 bytes.
const PREVIEW_BYTES: u64 = 16 * 1024 + 1;

/// A path or an address, which needs no lookup.
fn opens_directly(app: &str) -> bool {
    Path::new(app).exists()
        || app.contains("://")
        || (cfg!(windows) && (app.starts_with("ms-") || app.starts_with("shell:")))
}

/// Links that reach files, disks, other computers, shells or scripts.
const REFUSED_LINKS: &[&str] = &[
    "file", "smb", "cifs", "afp", "nfs", "ftp", "ftps", "sftp", "tftp", "scp", "dav", "davs", "webdav", "webdavs",
    "ssh", "telnet", "rlogin", "vnc", "rdp", "x-man-page", "iterm2", "shell", "search-ms", "javascript", "vbscript",
    "data", "applescript", "jnlp", "jnlps",
];

/// Whether `open_url` refuses this address, so there is nothing to approve.
pub fn is_refused_link(url: &str) -> bool {
    link_to_open(url).is_err()
}

/// Adds a missing `https://`. The address may come from a web page, so links that open files,
/// scripts or other computers are refused. Links that open an app need approval first.
fn link_to_open(url: &str) -> Result<String> {
    let url = url.trim();
    if url.starts_with("mailto:") || (cfg!(windows) && url.starts_with("ms-")) {
        return Ok(url.to_string());
    }
    let scheme = url
        .split_once("://")
        .map(|(scheme, _)| scheme.to_ascii_lowercase())
        .filter(|s| s.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)));
    match scheme.as_deref() {
        None => Ok(format!("https://{url}")),
        Some(scheme) if !scheme.starts_with(|c: char| c.is_ascii_alphabetic()) => {
            Err(anyhow!("{url} is not an address"))
        }
        // "git+ssh" is ssh too.
        Some(scheme) if scheme.split('+').any(|part| REFUSED_LINKS.contains(&part)) => Err(anyhow!(
            "{scheme}: links are not opened, because they reach files, other computers or scripts"
        )),
        Some(_) => Ok(url.to_string()),
    }
}

const SECRET_FOLDERS: &[&str] = &[
    ".ssh", ".gnupg", ".aws", ".azure", ".kube", ".docker", ".password-store", ".claude", ".codex", "keychains",
];

const SECRET_NAMES: &[&str] = &[
    // Command line sign-ins
    "credentials", "credentials.json", ".credentials.json", "credentials.toml",
    "application_default_credentials.json", ".netrc", "_netrc", ".npmrc", ".pypirc", ".pgpass",
    ".git-credentials", ".envrc",
    // Browser cookies and saved logins
    "cookies", "cookies.binarycookies", "cookies.sqlite", "login data", "login data for account", "web data",
    "logins.json", "key3.db", "key4.db", "signons.sqlite",
];

/// `.key` is missing because Keynote uses it too. `has_private_key` finds the real ones.
const SECRET_EXTENSIONS: &[&str] =
    &["env", "pem", "p12", "pfx", "p8", "ppk", "jks", "kdbx", "keychain", "keychain-db"];

/// Files with keys, passwords or sign-ins. What the agent reads is sent to the model, and a web page
/// may have talked it into reading them. Links and `..` are resolved first.
pub fn is_secret_file(path: &Path) -> bool {
    let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let parts: Vec<String> =
        path.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect();
    let Some(name) = parts.last() else { return false };
    // Databases keep recent entries in a file next to them.
    let name = ["-wal", "-shm", "-journal"].iter().find_map(|end| name.strip_suffix(end)).unwrap_or(name);
    let key_name = ["id_rsa", "id_dsa", "id_ecdsa", "id_ed25519"].iter().any(|key| name.starts_with(key));
    if name.ends_with(".pub") && (key_name || parts.iter().any(|p| p == ".ssh")) {
        return false;
    }
    let is_template = [".example", ".sample", ".template"].iter().any(|end| name.ends_with(end));
    let own_folder = buadive_core::paths::APP_DIR.to_lowercase();
    key_name
        || parts.iter().any(|p| SECRET_FOLDERS.contains(&p.as_str()))
        || parts.windows(2).any(|p| p[0] == ".config" && ["gcloud", "gh"].contains(&p[1].as_str()))
        || SECRET_NAMES.contains(&name)
        || name.rsplit_once('.').is_some_and(|(_, extension)| SECRET_EXTENSIONS.contains(&extension))
        || (name.starts_with(".env.") && !is_template)
        || name.starts_with(".claude.json")
        || (["config.json", "mcp-token"].iter().any(|own| name.starts_with(own)) && parts.contains(&own_folder))
}

/// Also finds keys inside other files, such as the JSON of a cloud service account.
fn has_private_key(text: &str) -> bool {
    text.split("-----BEGIN ")
        .skip(1)
        .any(|rest| rest.split("-----").next().is_some_and(|kind| kind.contains("PRIVATE KEY")))
}

pub(crate) fn home() -> PathBuf {
    buadive_core::paths::home_dir().unwrap_or_else(|| {
        if cfg!(windows) { r"C:\Users\Public".into() } else { std::env::temp_dir() }
    })
}

fn is_self_app_name(name: &str) -> bool {
    let low = name.trim().to_ascii_lowercase();
    let compact: String = low.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    compact == "titan" || compact == "buadive" || compact == "buadiveexe" || compact == "buadivecomputer"
}

fn collect_files(
    dir: &Path,
    depth: usize,
    max_depth: usize,
    query: Option<&str>,
    limit: usize,
    out: &mut Vec<FileEntry>,
) {
    if depth >= max_depth || out.len() >= limit {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        if out.len() >= limit {
            break;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name.eq_ignore_ascii_case("node_modules") || name.eq_ignore_ascii_case("target") {
            continue;
        }
        let meta = entry.metadata().ok();
        let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
        let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified_secs = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let matches = match query {
            Some(q) => name.to_ascii_lowercase().contains(q),
            None => true,
        };
        if matches {
            out.push(FileEntry {
                name,
                path: path.to_string_lossy().to_string(),
                is_dir,
                size_bytes,
                modified_secs,
            });
        }
        if is_dir && depth + 1 < max_depth {
            collect_files(&path, depth + 1, max_depth, query, limit, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_catalog_indexes_builtins_and_resolves_known_folders() {
        let cat = AppCatalog::default();
        cat.refresh_fast();
        let calc = cat.search(Some("calc"), 3);
        assert!(!calc.is_empty());
        assert_eq!(calc[0].name, "Calculator");

        let desktop = AppCatalog::resolve_known_path("Desktop");
        assert!(desktop.ends_with("Desktop"));
        let movies = if cfg!(target_os = "macos") { "Movies" } else { "Videos" };
        assert!(AppCatalog::resolve_known_path("videos").ends_with(movies));
        assert!(is_self_app_name("Titan"));
        assert!(is_self_app_name("buadive.exe"));
        assert!(cat.launch_app("Titan", None).is_err());
    }

    #[test]
    fn only_ordinary_links_open() {
        for (raw, opened) in [
            ("youtube.com", "https://youtube.com"),
            (" localhost:3000 ", "https://localhost:3000"),
            ("HTTP://example.com/a", "HTTP://example.com/a"),
            ("mailto:a@example.com", "mailto:a@example.com"),
            ("example.com/?next=https://a.example", "https://example.com/?next=https://a.example"),
            // Without the slashes these become harmless web addresses.
            ("javascript:alert(1)", "https://javascript:alert(1)"),
            ("file:/etc/hosts", "https://file:/etc/hosts"),
        ] {
            assert_eq!(link_to_open(raw).unwrap(), opened);
        }
        for raw in [
            "file:///etc/hosts", "FILE:///etc/hosts", "javascript://x", "smb://host/share", "ssh://host", "://x",
            "sftp://host", "git+ssh://host", "vnc://host", "x-man-page://ls", "applescript://x", "data://x", "1x://y",
        ] {
            assert!(link_to_open(raw).is_err(), "{raw}");
            assert!(is_refused_link(raw), "{raw}");
        }
    }

    #[test]
    fn links_that_open_an_app_are_passed_on() {
        for raw in ["spotify://track/1", "zoommtg://zoom.us/join?confno=1", "vscode://file/tmp/a.rs", "Slack://open"] {
            assert_eq!(link_to_open(raw).unwrap(), raw);
            assert!(!is_refused_link(raw));
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn only_apps_that_are_not_installed_are_left_to_the_system() {
        let cat = AppCatalog::default();
        for app in ["Calculator", "calc", "terminal", "Finder", "Keychain Access", "Titan", "/tmp", "https://example.com", ""] {
            assert!(!cat.is_unlisted(app), "{app}");
        }
        for app in ["Free Game From Downloads", "ms-free-game", "shell:free game"] {
            assert!(cat.is_unlisted(app), "{app}");
        }
    }

    #[test]
    fn secret_files_are_recognised_by_place_name_or_type() {
        for path in [
            "/u/me/.ssh/id_ed25519", "/u/me/.ssh/config", "/u/me/Desktop/id_rsa", "/u/me/.AWS/credentials",
            "/u/me/.config/gh/hosts.yml", "/u/me/.claude/.credentials.json", "/u/me/.claude.json",
            "/u/me/.claude.json.backup", "/u/me/app/.env", "/u/me/app/.env.local", "/u/me/app/prod.env",
            "/u/me/Library/Keychains/login.keychain-db", "/u/me/Chrome/Default/Login Data",
            "/u/me/Chrome/Default/Cookies-journal", "/u/me/Firefox/p/cookies.sqlite-wal", "/u/me/cert.PEM",
        ] {
            assert!(is_secret_file(Path::new(path)), "{path}");
        }
        for path in [
            "/u/me/.ssh/id_ed25519.pub", "/u/me/app/.env.example", "/u/me/app/config.json", "/u/me/Talk.key",
            "/u/me/Cookies/recipe.txt", "/u/me/environment.txt", "/u/me/.config/zed/settings.json",
        ] {
            assert!(!is_secret_file(Path::new(path)), "{path}");
        }
        let own = buadive_core::AppConfig::config_path();
        for name in ["config.json", "config.json.bad", "mcp-token"] {
            assert!(is_secret_file(&own.with_file_name(name)), "{name}");
        }
        assert!(!is_secret_file(Path::new("/u/me/app/mcp-token")));
    }

    #[test]
    fn a_secret_cannot_be_read_through_another_path() {
        let root = std::env::temp_dir().join(format!("buadive-secrets-{}", std::process::id()));
        std::fs::create_dir_all(root.join(".ssh")).unwrap();
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join(".ssh").join("deploy"), "secret").unwrap();
        std::fs::write(root.join("docs").join("notes.txt"), "hello").unwrap();
        std::fs::write(root.join("docs").join("server.key"), "-----BEGIN RSA PRIVATE KEY-----\nabc").unwrap();
        std::fs::write(root.join("docs").join("cloud.json"), r#"{"private_key": "-----BEGIN PRIVATE KEY-----\nabc"}"#)
            .unwrap();
        let read = |path: PathBuf| AppCatalog::read_file_preview(&path.to_string_lossy(), 1000);

        assert_eq!(read(root.join("docs").join("notes.txt")).unwrap(), "hello");
        assert!(read(root.join("docs").join("..").join(".ssh").join("deploy")).is_err());
        assert!(read(root.join("docs").join("server.key")).is_err());
        assert!(read(root.join("docs").join("cloud.json")).is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join(".ssh").join("deploy"), root.join("docs").join("link.txt")).unwrap();
            assert!(read(root.join("docs").join("link.txt")).is_err());
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_long_file_is_cut_and_a_short_one_is_not() {
        let path = std::env::temp_dir().join(format!("buadive-preview-{}.txt", std::process::id()));
        std::fs::write(&path, "é".repeat(150)).unwrap();
        let read = |max| AppCatalog::read_file_preview(&path.to_string_lossy(), max).unwrap();
        assert_eq!(read(150), "é".repeat(150));
        assert_eq!(read(100), format!("{}\n... [truncated]", "é".repeat(100)));
        std::fs::write(&path, "🌊".repeat(9000)).unwrap();
        assert_eq!(read(4000), format!("{}\n... [truncated]", "🌊".repeat(4000)));
        std::fs::remove_file(path).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn something_that_never_ends_is_not_read() {
        for path in ["/dev/zero", "/tmp"] {
            let error = AppCatalog::read_file_preview(path, 1000).unwrap_err().to_string();
            assert!(error.contains("is not a file"), "{path}: {error}");
        }
    }

    #[test]
    fn a_folder_that_cannot_be_listed_is_an_error_not_empty() {
        let file = std::env::temp_dir().join(format!("buadive-not-a-folder-{}.txt", std::process::id()));
        std::fs::write(&file, "x").unwrap();
        assert!(AppCatalog::list_files_sorted(file.to_str(), None, 10, false).is_err());
        std::fs::remove_file(file).unwrap();
    }
}
