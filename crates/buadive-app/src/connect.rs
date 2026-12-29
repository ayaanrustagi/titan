//! Dive 3 Phase 5 one-command MCP client installer (`buadive connect`, inspired by Freefall).
//!
//! Registers `buadive mcp` in Claude Code through its own `claude mcp` command, with a `--dry-run`
//! preview. Claude Code rewrites its config file while it runs, so editing that file could lose data.

use anyhow::{bail, ensure, Context, Result};
use std::path::Path;
use std::process::{Command, Stdio};

const SERVER: &str = "buadive";

fn ensure_claude(client: &str) -> Result<()> {
    match client.trim().to_ascii_lowercase().as_str() {
        "claude" | "claude-code" => Ok(()),
        other => bail!("Unknown client '{other}'. Supported: claude"),
    }
}

/// `--` keeps Claude Code from reading the command's own arguments as options.
fn add_args(exe: &str) -> [&str; 8] {
    ["mcp", "add", "--scope", "user", SERVER, "--", exe, "mcp"]
}

fn claude_command(cli: &Path) -> Command {
    let mut command = Command::new(cli);
    command.env_clear().envs(buadive_providers::clean_provider_env()).stdin(Stdio::null());
    command
}

pub fn run_connect(client: &str, dry_run: bool) -> Result<()> {
    ensure_claude(client)?;
    let exe = std::env::current_exe().context("Could not locate the buadive program")?;
    let exe = exe.to_str().context("The path of the buadive program is not valid text")?;
    if dry_run {
        println!("[dry-run] Would run: claude mcp add --scope user {SERVER} -- \"{exe}\" mcp");
        return Ok(());
    }
    let cli = buadive_providers::resolve_executable("claude")
        .context("Claude Code was not found. Install it, then run this again.")?;
    // `add` refuses a name that exists, and the program may have moved since. Usually there is
    // nothing to remove, so a failure here says nothing.
    let _ = claude_command(&cli)
        .args(["mcp", "remove", "--scope", "user", SERVER])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let status = claude_command(&cli)
        .args(add_args(exe))
        .status()
        .with_context(|| format!("Could not run {}", cli.display()))?;
    ensure!(status.success(), "Claude Code did not accept the Titan server");
    println!("Connected Claude Code (command: {exe} mcp)");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_only_in_claude_code() {
        for name in ["claude", " Claude-Code "] {
            assert!(ensure_claude(name).is_ok(), "{name}");
        }
        for name in ["codex", "cursor", "all", ""] {
            assert!(ensure_claude(name).is_err(), "{name}");
        }
    }

    #[test]
    fn passes_the_program_path_as_one_argument_after_the_separator() {
        let exe = "/Applications/Titan.app/Contents/MacOS/buadive";
        let args = add_args(exe);
        let at = args.iter().position(|a| *a == "--").unwrap();
        assert_eq!(args[at + 1..], [exe, "mcp"]);
        assert!(args[..at].windows(2).any(|w| w == ["--scope", "user"]));
    }
}
