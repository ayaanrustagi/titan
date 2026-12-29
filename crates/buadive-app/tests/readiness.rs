#![cfg(windows)]
use buadive_core::Uuid;
use std::{fs, process::Command};

#[test]
fn a_provider_this_build_does_not_offer_stops_the_run_before_tool_dispatch() {
    let root = std::env::temp_dir().join(format!("buadive-model-{}", Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    for provider in ["openai", "codx"] {
        let output = Command::new(env!("CARGO_BIN_EXE_buadive"))
            .env("APPDATA", &root)
            .args(["run", "Open Calculator", "--provider", provider, "--no-cursor"])
            .output()
            .unwrap();
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(error.contains("Unknown provider"), "{error}");
        assert!(!String::from_utf8_lossy(&output.stdout).contains("(ToolCall)"));
    }
    fs::remove_dir_all(root).unwrap();
}
