//! What the welcome page finds on a Mac without Claude Code, and after each step. Uses its own
//! empty home folder and a stand-in for `claude`, so the real one is never started.
#![cfg(target_os = "macos")]

use std::{env, fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

use buadive_core::ProviderKind;
use buadive_providers::discovery::discover_provider;

const WORKER: &str = "TITAN_CHECK_WORKER";

#[test]
fn claude_code_is_found_once_it_is_there_and_signed_in() {
    if env::var_os(WORKER).is_some() {
        return tokio::runtime::Runtime::new().unwrap().block_on(walk_through());
    }
    // A Mac with a copy for every user cannot play one without.
    if ["/opt/homebrew/bin/claude", "/usr/local/bin/claude"].iter().any(|path| Path::new(path).exists()) { return; }
    let home = env::temp_dir().join(format!("titan-check-{}", std::process::id()));
    fs::create_dir_all(&home).unwrap();
    let done = Command::new(env::current_exe().unwrap())
        .args(["--exact", "claude_code_is_found_once_it_is_there_and_signed_in", "--nocapture"])
        .env_clear().env(WORKER, "1").env("HOME", &home).env("TMPDIR", &home).env("PATH", "/usr/bin:/bin")
        .output().unwrap();
    fs::remove_dir_all(&home).unwrap();
    assert!(done.status.success(), "{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr));
}

async fn walk_through() {
    let look = || async {
        let found = discover_provider(ProviderKind::Claude, false).await;
        (found.installed, found.signed_in, found.account_email)
    };
    assert_eq!(look().await, (false, None, None), "an empty Mac");

    let bin = env::home_dir().unwrap().join(".local/bin");
    fs::create_dir_all(&bin).unwrap();
    let answer = |body: &str| {
        let path = bin.join("claude");
        fs::write(&path, format!("#!/bin/sh\n[ \"$*\" = \"auth status\" ] || exit 64\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    };
    answer(r#"echo '{"loggedIn":false}'; exit 1"#);
    assert_eq!(look().await, (true, Some(false), None), "installed, not signed in");

    answer(r#"echo '{"loggedIn":true,"authMethod":"console","email":"a@b.c"}'"#);
    assert_eq!(look().await, (true, Some(false), None), "an account without a plan");

    answer(r#"echo '{"loggedIn":true,"authMethod":"claude.ai","subscriptionType":"pro","email":"a@b.c"}'"#);
    assert_eq!(look().await, (true, Some(true), Some("a@b.c".into())), "ready");
}
