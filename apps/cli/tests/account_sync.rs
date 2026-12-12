//! Explicitly invalid or noninteractive requests. Never use a real account.
use std::process::{Command, Output, Stdio};

fn rejected(args: &[&str]) -> Output {
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(
        std::env::var_os("MW_TEST_AI_CLI").unwrap_or_else(|| env!("CARGO_BIN_EXE_mw").into()),
    )
    .current_dir(dir.path())
    .args(["account", "sync"])
    .args(args)
    .stdin(Stdio::null())
    .output()
    .unwrap();
    assert!(!out.status.success() && out.stdout.is_empty());
    out
}

#[test]
fn rejects_malformed_targets_before_contacting_the_provider() {
    for args in [
        [
            "preview",
            "viewer",
            "star",
            "https://example.org/owner/project",
        ],
        ["preview", "viewer", "unstar", "missing-slash"],
        ["preview", "viewer", "follow", "VIEWER"],
        ["preview", "viewer", "unfollow", "owner/project"],
        ["preview", "viewer", "purchase", "owner/project"],
    ] {
        rejected(&args);
    }
}

#[test]
fn apply_requires_a_human_terminal_even_when_a_fingerprint_is_supplied() {
    let out = rejected(&["apply", "{}", "--confirm", "example"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("interactive terminal"));
}
