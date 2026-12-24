//! Rule entries that select nothing or name an unread runner (issue #8749).

use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use std::process::Command;

const NAMES: [&str; 36] = [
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
    "react-traits",
    "react-traits-off",
    "react-traits-only",
    "react-traits-root-key",
    "read-entrypoint-reachability",
    "read-forbidden-dependencies",
    "read-no-retries",
    "read-no-serial",
    "repository",
    "supported-hint",
    "two-entries",
    "unread-disabled",
    "unread-dotnet",
    "unread-playwright",
    "unread-react-traits",
    "unread-swift",
    "unread-vitest",
    "unread-vitest-on-playwright-rule",
    "unread-with-project",
    "unsupported-dotnet",
    "unsupported-tests",
];

#[test]
fn rule_target_warnings_match_snapshot() {
    let root = rules_path("options-audit", "fixture", "issue-8749");
    let cases = NAMES.map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    assert_saved_fixture("rule_target_warnings", &cases);
}

fn check(config: &str, extra: &[&str]) -> (Option<i32>, String, String) {
    let root = rules_path("options-audit", "fixture", "issue-8749");
    let out = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--jobs", "1", "--lock-timeout", "0", "check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join(config))
        .args(extra)
        .output()
        .unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (out.status.code(), text(out.stdout), text(out.stderr))
}

#[test]
fn an_entry_without_a_target_or_with_an_unread_runner_stops_the_run() {
    for (config, detail) in [
        ("no-target.yml:2", "has no target"),
        ("include-only.yml:2", "`include` only narrows a target"),
        ("two-entries.yml:", "rules[1] (rule `unique-exports`)"),
        ("unread-vitest.yml:5", "sets `tests.vitest`"),
        ("unread-with-project.yml:8", "sets `tests.vitest`"),
    ] {
        let (code, stdout, stderr) = check(config.split(':').next().unwrap(), &[]);
        assert_eq!(code, Some(2), "{config}: {stderr}");
        assert_eq!(stdout, "", "{config}");
        assert!(
            stderr.contains(config) && stderr.contains(detail),
            "{stderr}"
        );
    }
}

#[test]
fn an_unknown_project_name_warns_and_passes() {
    let (code, _, stderr) = check("mocks-unknown.yml", &[]);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(
        stderr.contains("mocks-unknown.yml:11: rules[0] ("),
        "{stderr}"
    );
}

#[test]
fn assert_no_fetch_warns_while_its_check_is_off_unless_it_is_excluded() {
    let detail = "react-traits-off.yml:4: rules[0] (assert-no-fetch) does nothing";
    let (code, _, stderr) = check("react-traits-off.yml", &[]);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(stderr.contains(detail), "{stderr}");
    for config in ["react-traits-off.yml", "react-traits.yml"] {
        for extra in [["--skip", "assert-no-fetch"], ["--only", "unique-exports"]] {
            let (code, stdout, _) = check(config, &[extra[0], extra[1], "--format", "json"]);
            assert_eq!(code, Some(0), "{config} {extra:?}: {stdout}");
            assert!(
                stdout.contains(r#""warnings":[]"#),
                "{config} {extra:?}: {stdout}"
            );
        }
    }
}
