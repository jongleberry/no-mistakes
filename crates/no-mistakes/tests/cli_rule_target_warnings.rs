//! Rule entries that select nothing (issue #8749).

use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use std::process::Command;

const NAMES: [&str; 20] = [
    "disabled",
    "empty-projects",
    "include-only",
    "mocks-both",
    "mocks-narrowed",
    "mocks-playwright",
    "mocks-project",
    "mocks-repository",
    "mocks-runner-config",
    "mocks-unknown",
    "mocks-unknown-mixed",
    "mocks-vitest",
    "no-target",
    "playwright-apps",
    "project",
    "repository",
    "supported-hint",
    "two-entries",
    "unsupported-dotnet",
    "unsupported-tests",
];

#[test]
fn rule_target_warnings_match_snapshot() {
    let root = rules_path("options-audit", "fixture", "issue-8749");
    let cases = NAMES.map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    assert_saved_fixture("rule_target_warnings", &cases);
}

#[test]
fn an_entry_without_a_target_warns_and_passes() {
    let root = rules_path("options-audit", "fixture", "issue-8749");
    for config in ["no-target.yml", "include-only.yml", "mocks-unknown.yml"] {
        let out = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["--jobs", "1", "check", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(root.join(config))
            .output()
            .unwrap();
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.code(), Some(0), "{config}: {stderr}");
        assert!(stderr.contains(&format!("{config}:")), "{stderr}");
        assert!(stderr.contains("rules[0] ("), "{stderr}");
    }
}
