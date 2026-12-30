//! Only install the provider chosen by the user. Leave sign-in to the vendor CLI.
#[cfg(target_os = "macos")]
use std::{collections::HashMap, path::Path};
use anyhow::{Context, Result, ensure};
use buadive_core::ProviderKind;
use buadive_cursor::AppCatalog;
use buadive_providers::{
    discovery::{account_env, command_for_provider, login_command_for_provider, signed_in},
    resolve_executable,
};

#[cfg(windows)]
pub const INSTALL_NOTE: &str = "Windows Package Manager will install the CLI and dependencies.";
#[cfg(target_os = "macos")]
pub const INSTALL_NOTE: &str = "Homebrew will install the CLI.";

#[cfg(target_os = "macos")]
pub fn package(kind: &ProviderKind) -> Option<&'static str> {
    use ProviderKind::*;
    Some(match kind {
        Codex => "--cask codex",
        Antigravity => "--cask antigravity-cli",
        OpenCode => "--formula opencode",
        _ => return None,
    })
}

#[cfg(windows)]
pub fn package(kind: &ProviderKind) -> Option<&'static str> {
    buadive_providers::discovery::winget_package(command_for_provider(kind))
}

/// The install command from Claude Code's setup page. It shows no progress of its own.
#[cfg(target_os = "macos")]
const CLAUDE_INSTALLER: &str = "set -o pipefail; echo 'Installing Claude Code from claude.ai. This can take a few minutes.'; \
    curl -fsSL https://claude.ai/install.sh | bash";

/// True when the app can start the install itself, instead of only opening a guide.
pub fn installs(kind: &ProviderKind) -> bool {
    package(kind).is_some() || (cfg!(target_os = "macos") && *kind == ProviderKind::Claude)
}

/// Runs Anthropic's own installer in Terminal, where the user can read along and stop it.
#[cfg(target_os = "macos")]
async fn install_claude() -> Result<String> {
    let env = account_env(&ProviderKind::Claude, None)?;
    let finished = account_window("/bin/bash".into(), vec!["-c", CLAUDE_INSTALLER], env).await?;
    ensure!(finished && resolve_executable(command_for_provider(&ProviderKind::Claude)).is_some(),
        "The install did not finish. Try again, or install it yourself.");
    Ok("Claude Code is installed. Now sign in with your Claude plan.".into())
}

fn guide(kind: &ProviderKind) -> Option<&'static str> {
    use ProviderKind::*;
    Some(match kind {
        // Its own installer keeps one copy in ~/.local/bin. Homebrew would add a second one.
        Claude => "https://code.claude.com/docs/en/setup",
        Cursor => "https://cursor.com/docs/cli/installation",
        Kiro => "https://kiro.dev/docs/cli/",
        Grok => "https://docs.x.ai/",
        Pi => "https://pi.dev/",
        _ => return None,
    })
}

/// The Default Claude account is the login of the user's own Claude Code, so signing out of it
/// here would sign out every terminal and editor too.
pub fn shared_login(kind: &ProviderKind, id: Option<buadive_core::Uuid>) -> bool {
    *kind == ProviderKind::Claude && id.is_none()
}

#[cfg(windows)]
/// `winget install` reports an up-to-date package as an error.
fn already_installed(code: Option<i32>) -> bool {
    const UPDATE_NOT_APPLICABLE: i32 = 0x8A15_002B_u32 as i32;
    const PACKAGE_ALREADY_INSTALLED: i32 = 0x8A15_0061_u32 as i32;
    matches!(code, Some(UPDATE_NOT_APPLICABLE | PACKAGE_ALREADY_INSTALLED))
}

#[cfg(target_os = "macos")]
const BREW_INSTALL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5 * 60);

#[cfg(target_os = "macos")]
fn brew_install_command(brew: &Path, package: &str) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new(brew);
    cmd.arg("install")
        .args(package.split(' '))
        .env("NONINTERACTIVE", "1")
        .env("HOMEBREW_NO_AUTO_UPDATE", "1")
        .env("HOMEBREW_NO_INSTALL_CLEANUP", "1")
        .env("HOMEBREW_NO_ENV_HINTS", "1")
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true);
    cmd
}

#[cfg(target_os = "macos")]
async fn install_package(package: &str) -> Result<()> {
    let Some(brew) = resolve_executable("brew") else {
        AppCatalog::open_url("https://brew.sh")?;
        anyhow::bail!("Install Homebrew, then retry.");
    };
    let mut child = brew_install_command(&brew, package)
        .spawn()
        .context("Homebrew could not start")?;
    let status = tokio::time::timeout(BREW_INSTALL_TIMEOUT, child.wait())
        .await
        .map_err(|_| {
            anyhow::anyhow!(
                "Homebrew install timed out. Run `brew install {package}` in Terminal."
            )
        })??;
    ensure!(status.success(), "Homebrew could not install it. Run `brew install {package}` in Terminal.");
    Ok(())
}

#[cfg(target_os = "macos")]
pub async fn speech_runtime() -> Result<()> {
    Ok(())
}

#[cfg(windows)]
async fn install_package(id: &str) -> Result<()> {
    let Some(path) = resolve_executable("winget") else {
        AppCatalog::open_url("https://apps.microsoft.com/detail/9nblggh4nns1")?;
        anyhow::bail!("Get App Installer from Microsoft, then retry.");
    };
    let status = tokio::process::Command::new(path)
        .args([
            "install",
            "--exact",
            "--id",
            id,
            "--source",
            "winget",
            "--silent",
            "--disable-interactivity",
            "--accept-source-agreements",
            "--accept-package-agreements",
        ])
        .creation_flags(0x08000000)
        .status()
        .await
        .context("Windows Package Manager could not start")?;
    ensure!(
        status.success() || already_installed(status.code()),
        "WinGet could not install {id} ({status}). Check App Installer and retry."
    );
    Ok(())
}

#[cfg(windows)]
pub async fn speech_runtime() -> Result<()> {
    let system = std::path::PathBuf::from(
        std::env::var_os("SystemRoot").context("Missing Windows directory")?,
    )
    .join("System32");
    let missing = || [
        "vcruntime140.dll",
        "vcruntime140_1.dll",
        "msvcp140.dll",
        "msvcp140_1.dll",
    ]
    .iter()
    .any(|name| !system.join(name).is_file());
    if missing() {
        install_package("Microsoft.VCRedist.2015+.x64").await?;
        ensure!(!missing(), "Visual C++ Runtime files are missing. Repair it in Windows Settings, then retry.");
    }
    Ok(())
}

pub async fn setup(kind: &ProviderKind, installed: bool, id: Option<buadive_core::Uuid>, logout: bool) -> Result<String> {
    ensure!(installed || !logout, "Provider not installed.");
    ensure!(!logout || !shared_login(kind, id), "Claude Code manages this sign-in. Run `claude auth logout` in Terminal to end it.");
    let command = command_for_provider(kind);
    if !installed {
        #[cfg(target_os = "macos")]
        if *kind == ProviderKind::Claude { return install_claude().await; }
        if let Some(id) = package(kind) {
            install_package(id).await?;
            ensure!(
                resolve_executable(command).is_some(),
                "Installed. Restart Titan to find it."
            );
            return Ok(format!(
                "{} installed. Choose Sign in to connect your account.",
                kind.short_name()
            ));
        }
        AppCatalog::open_url(guide(kind).context("Use an API key in Controls")?)?;
        return Ok("Follow the provider instructions, then refresh models.".into());
    }
    let path = resolve_executable(command)
        .context("Provider missing. Refresh models and install it again.")?;
    if !logout && signed_in(kind, &path, id).await == Some(true) {
        return Ok(format!("{} is signed in.", kind.short_name()));
    }
    let args = auth_args(kind, logout)?;
    // The vendor owns the interactive OAuth browser/device flow. Never put
    // tokens in the UI, command line, trace, or the parent process environment.
    let mut window = tokio::spawn(account_window(path.clone(), args, account_env(kind, id)?));
    // OAuth may have completed while the CLI is still waiting for its terminal to close.
    let finished = loop {
        tokio::select! {
            finished = &mut window => break finished??,
            _ = tokio::time::sleep(std::time::Duration::from_secs(2)), if *kind == ProviderKind::Antigravity => {
                if signed_in(kind, &path, id).await == Some(!logout) {
                    return Ok(if logout {"Signed out."} else {"Signed in."}.into());
                }
            }
        }
    };
    let confirmed = signed_in(kind, &path, id).await;
    // Claude Code also takes accounts that pay per use. This app only runs on a plan.
    ensure!(*kind != ProviderKind::Claude || logout || !finished || confirmed != Some(false),
        "That account has no paid Claude plan. Sign in with one that has Pro, Max or Team.");
    ensure!(confirmed.map_or(finished, |yes| yes != logout),
        "Account change unfinished. Try again or refresh models.");
    let label = match (logout, confirmed) {
        (_, None) => "account window closed. Check your provider to confirm.",
        (true, _) => "signed out.",
        _ => "signed in.",
    };
    Ok(format!("{} {label}", kind.short_name()))
}

/// Runs the vendor's command in its own console and reports whether it succeeded.
#[cfg(windows)]
async fn account_window(
    path: std::path::PathBuf, args: Vec<&'static str>, env: std::collections::HashMap<String, String>,
) -> Result<bool> {
    let mut cmd = buadive_providers::discovery::spawn_cli_command(&path, &args);
    cmd.current_dir(std::env::temp_dir()).env_clear().envs(env)
        .creation_flags(0x00000010); // CREATE_NEW_CONSOLE
    let mut child = cmd.spawn().context("Could not open the provider window")?;
    Ok(child.wait().await?.success())
}

/// Runs the vendor's command in Terminal and reports whether it succeeded.
#[cfg(target_os = "macos")]
async fn account_window(
    path: std::path::PathBuf, args: Vec<&'static str>, env: HashMap<String, String>,
) -> Result<bool> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    let dir = std::env::temp_dir().join(format!("buadive-account-{}", buadive_core::Uuid::new_v4()));
    std::fs::DirBuilder::new().mode(0o700).create(&dir)?;
    let (script, status) = (dir.join("Titan account.command"), dir.join("status"));
    std::fs::write(&script, account_script(&path, &args, &env, &status))?;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700))?;
    let opened = tokio::process::Command::new("/usr/bin/open").args(["-a", "Terminal"]).arg(&script).status().await?;
    ensure!(opened.success(), "Could not open Terminal");
    let started = std::time::Instant::now();
    let code = loop {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        let code = std::fs::read_to_string(&status).unwrap_or_default();
        if code.ends_with('\n') || started.elapsed().as_secs() > 15 * 60 { break code; }
    };
    let _ = std::fs::remove_dir_all(dir);
    Ok(code.trim() == "0")
}

/// Starts from an empty environment like the other provider calls. Only values this app changed
/// are written out, so inherited secrets never reach the file.
#[cfg(target_os = "macos")]
fn account_script(path: &Path, args: &[&str], env: &HashMap<String, String>, status: &Path) -> String {
    let quote = |s: &str| format!("'{}'", s.replace('\'', r"'\''"));
    let mut changed: Vec<_> = env.iter()
        .filter(|(k, v)| std::env::var(k).ok().as_ref() != Some(v) || *k == "PATH")
        .map(|(k, v)| quote(&format!("{k}={v}")))
        .collect();
    changed.sort();
    let command: Vec<_> = std::iter::once(path.to_string_lossy().into_owned())
        .chain(args.iter().map(|a| a.to_string())).map(|a| quote(&a)).collect();
    // A closing window can send more than one signal. Only the first counts, or the second would
    // end the script before it has said how it went, and the app would wait for that in vain.
    format!(
        "#!/bin/sh\nSTATUS={}\ntrap 'echo $? > \"$STATUS\"' EXIT\n\
         trap 'trap \"\" HUP INT TERM; echo 1 > \"$STATUS\"; exit 1' HUP INT TERM\ncd \"$HOME\"\n\
         env -i HOME=\"$HOME\" USER=\"$USER\" LOGNAME=\"$LOGNAME\" SHELL=\"$SHELL\" TERM=\"$TERM\" \
         TMPDIR=\"$TMPDIR\" LANG=\"${{LANG:-en_US.UTF-8}}\" {} {}\n",
        quote(&status.to_string_lossy()), changed.join(" "), command.join(" "),
    )
}

#[cfg(target_os = "macos")]
#[test]
fn brew_install_disables_auto_update() {
    let cmd = brew_install_command(Path::new("/opt/homebrew/bin/brew"), "--cask antigravity-cli");
    let std_cmd = cmd.as_std();
    let args: Vec<_> = std_cmd.get_args().map(|a| a.to_string_lossy()).collect();
    assert_eq!(args, ["install", "--cask", "antigravity-cli"]);
    let envs: HashMap<_, _> = std_cmd
        .get_envs()
        .filter_map(|(k, v)| Some((k.to_string_lossy(), v?.to_string_lossy())))
        .collect();
    assert_eq!(envs.get("NONINTERACTIVE").map(AsRef::as_ref), Some("1"));
    assert_eq!(envs.get("HOMEBREW_NO_AUTO_UPDATE").map(AsRef::as_ref), Some("1"));
    assert_eq!(envs.get("HOMEBREW_NO_INSTALL_CLEANUP").map(AsRef::as_ref), Some("1"));
    assert_eq!(envs.get("HOMEBREW_NO_ENV_HINTS").map(AsRef::as_ref), Some("1"));
}

#[cfg(target_os = "macos")]
#[test]
fn the_app_installs_claude_code_itself() {
    assert!(installs(&ProviderKind::Claude));
    assert!(!installs(&ProviderKind::Kiro));
}

/// Runs the install line with a `curl` that never touches the network.
#[cfg(target_os = "macos")]
#[test]
fn the_claude_installer_runs_what_it_downloads_and_reports_failure() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("titan-install-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (curl, script, status, made) = (dir.join("curl"), dir.join("run"), dir.join("status"), dir.join("made"));
    let env = HashMap::from([("PATH".to_string(), format!("{}:/usr/bin:/bin", dir.display()))]);
    std::fs::write(&script, account_script(Path::new("/bin/bash"), &["-c", CLAUDE_INSTALLER], &env, &status)).unwrap();
    let run = |answer: &str| {
        std::fs::write(&curl, format!("#!/bin/sh\n{answer}\n")).unwrap();
        std::fs::set_permissions(&curl, std::fs::Permissions::from_mode(0o700)).unwrap();
        std::process::Command::new("/bin/sh").arg(&script).output().unwrap();
        std::fs::read_to_string(&status).unwrap()
    };
    let asked = r#"[ "$*" = "-fsSL https://claude.ai/install.sh" ] || exit 9"#;
    assert_eq!(run(&format!("{asked}\necho 'touch \"{}\"'", made.display())), "0\n");
    assert!(made.is_file());
    assert_eq!(run("exit 22"), "22\n", "a failed download is not a finished install");
    assert_eq!(run("echo 'exit 5'"), "5\n");
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(target_os = "macos")]
#[test]
fn account_script_passes_arguments_and_reports_the_exit_code() {
    let dir = std::env::temp_dir().join(format!("bua account's {}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (script, status) = (dir.join("run"), dir.join("status"));
    let env = HashMap::from([("CODEX_HOME".to_string(), "/tmp/it's here".to_string())]);
    for (test, code) in [("test \"$CODEX_HOME\" = \"/tmp/it's here\" && test -z \"$BUA_LEAK\"", "0\n"), ("exit 3", "3\n"),
        ("kill -HUP $PPID", "1\n"), ("kill -HUP $PPID; kill -INT $PPID; exit 0", "1\n")] {
        std::fs::write(&script, account_script(Path::new("/bin/sh"), &["-c", test], &env, &status)).unwrap();
        std::process::Command::new("/bin/sh").arg(&script).env("BUA_LEAK", "1").status().unwrap();
        assert_eq!(std::fs::read_to_string(&status).unwrap(), code);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

fn auth_args(kind: &ProviderKind, logout: bool) -> Result<Vec<&'static str>> {
    ensure!(!kind.is_byok(), "Use API settings for this provider.");
    // Pi uses interactive /login and /logout commands inside its terminal.
    if *kind == ProviderKind::Pi { return Ok(vec![]); }
    let mut args: Vec<_> = login_command_for_provider(kind).split_whitespace().skip(1).collect();
    ensure!(args.last() == Some(&"login"), "Unsupported authentication command.");
    if logout { *args.last_mut().unwrap() = "logout"; }
    Ok(args)
}

#[test]
fn auth_commands_use_the_vendor_entrypoint() {
    use ProviderKind::*;
    for kind in [Antigravity, Codex, Cursor, Grok, Kiro] {
        assert_eq!(auth_args(&kind, true).unwrap(), ["logout"]);
        assert_eq!(auth_args(&kind, false).unwrap(), ["login"]);
    }
    for kind in [Claude, OpenCode] {
        assert_eq!(auth_args(&kind, true).unwrap(), ["auth", "logout"]);
        assert_eq!(auth_args(&kind, false).unwrap(), ["auth", "login"]);
    }
    assert!(auth_args(&OpenAiByok, true).is_err());
}

#[test]
fn only_the_default_claude_login_is_shared() {
    assert!(shared_login(&ProviderKind::Claude, None));
    assert!(!shared_login(&ProviderKind::Claude, Some(buadive_core::Uuid::new_v4())));
    assert!(!shared_login(&ProviderKind::Codex, None));
}

#[tokio::test]
async fn the_shared_claude_login_is_never_signed_out() {
    assert!(setup(&ProviderKind::Claude, true, None, true).await.is_err());
}

#[cfg(target_os = "macos")]
#[test]
fn claude_code_comes_from_its_own_installer() {
    assert_eq!(package(&ProviderKind::Claude), None);
    assert!(guide(&ProviderKind::Claude).unwrap().starts_with("https://code.claude.com/"));
}

#[cfg(windows)]
#[test]
fn up_to_date_packages_are_not_install_failures() {
    assert!(already_installed(Some(0x8A15_002B_u32 as i32)));
    assert!(already_installed(Some(0x8A15_0061_u32 as i32)));
    assert!(!already_installed(Some(1)));
    assert!(!already_installed(None));
}

#[test]
fn every_subscription_has_an_install_path() {
    for kind in ProviderKind::all_byos() {
        assert!(package(kind).is_some() || guide(kind).is_some());
        assert_eq!(
            login_command_for_provider(kind).split_whitespace().next(),
            Some(command_for_provider(kind))
        );
    }
    #[cfg(windows)]
    assert_eq!(package(&ProviderKind::Codex), Some("OpenAI.Codex"));
}
