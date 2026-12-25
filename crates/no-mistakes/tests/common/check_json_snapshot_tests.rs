use super::runtime::{reject_lock_timeout, snapshot_command_args};
use super::*;
use std::path::Path;
#[test]
fn snapshot_check_waits_unbounded_for_the_invocation_lock() {
    assert_eq!(
        snapshot_command_args("2"),
        ["--lock-timeout", "0", "--jobs", "2", "check", "--root"]
    );
}

#[test]
#[should_panic(expected = "at --jobs 2; this is not a snapshot difference")]
fn lock_timeout_report_is_not_a_snapshot_difference() {
    reject_lock_timeout(
        r#"{"error":{"exitCode":75,"kind":"lock_timeout","holder":{"command":"no-mistakes","ageSeconds":1}}}"#,
        1,
        Path::new("fixture"),
        2,
    );
}

#[test]
#[should_panic(expected = "at --jobs 1; this is not a snapshot difference")]
fn process_exit_75_is_not_a_snapshot_difference() {
    reject_lock_timeout("", 75, Path::new("fixture"), 1);
}

#[test]
fn ordinary_check_report_is_not_a_lock_timeout() {
    reject_lock_timeout(
        r#"{"exitCode":1,"rules":[],"advisories":[{"message":"live root"}]}"#,
        1,
        Path::new("fixture"),
        1,
    );
}

#[test]
#[should_panic(
    expected = "large-on hit the check deadline at --jobs 1 (exit 124): command timed out after 120 seconds during check.analysis"
)]
fn check_deadline_takes_precedence_over_job_parity() {
    let timed_out = serde_json::from_str(include_str!(
        "../../../../test-cases/check-json-snapshot/analysis-deadline.json"
    ))
    .expect("saved deadline report");
    let completed = serde_json::json!({"exitCode": 1, "report": {"rules": []}});
    assert_job_parity("large-on", &timed_out, &completed);
}

#[test]
fn normalization_keeps_repo_paths_and_cr_line_endings_stable() {
    let repo = repo_roots()
        .iter()
        .max_by_key(|item| item.len())
        .expect("repo root");
    let config = format!("{repo}/test-cases/rules/example.yml");
    let raw = serde_json::json!({
        "file": config,
        "message": "line\r\nnext\r",
    })
    .to_string();
    let normalized = normalize_report(&raw, &[]);
    assert!(
        normalized.contains("<repo>/test-cases/rules/example.yml"),
        "{normalized}"
    );
    assert!(!normalized.contains("<temp>"), "{normalized}");
    assert!(normalized.contains("line\\nnext\\n"), "{normalized}");
}

#[test]
fn normalization_collapses_machine_specific_json() {
    let shuffled = r#"{
      "warnings": ["/tmp/xyz/out.json", "pid: 4242 took 12.5ms", "/private/tmp/abc/file.yml"],
      "rules": [{"message": "3 lines", "file": "/repo/fixture/fail/CLAUDE.md", "rule": "agents-md-max-size", "line": 1}],
      "timings": [{"pid": 99, "name": "rules", "elapsedMs": 3.25}]
    }"#;
    let windows = r#"{
      "rules": [{"rule": "agents-md-max-size", "file": "/repo/fixture/fail/CLAUDE.md", "line": 1, "message": "3 lines"}],
      "timings": [{"elapsedMs": 3.25, "pid": 99, "name": "rules"}],
      "warnings": ["C:\\Users\\runner\\AppData\\Local\\Temp\\nmabc\\CLAUDE.md", "/var/folders/ab/cd/T/xyz/out.json", "pid: 4242 took 12.5ms"]
    }"#;
    let first = normalize_report(shuffled, &["/repo/fixture/fail".to_string()]);
    let second = normalize_report(windows, &["/repo/fixture/fail".to_string()]);
    assert_eq!(
        first, second,
        "posix and windows temp paths must normalize together"
    );
    let value: Value = serde_json::from_str(&first).unwrap();
    assert_eq!(value["rules"][0]["file"], "CLAUDE.md");
    assert_eq!(value["timings"][0]["elapsedMs"], "<timing>");
    assert_eq!(value["timings"][0]["pid"], "<pid>");
    assert!(first.contains("pid <pid> took <timing>"));
    assert!(!first.contains("/tmp"));
    assert!(!first.contains("AppData"));
    assert!(!first.contains("var/folders"));
    assert!(!first.contains("4242"));
    assert!(!second.contains("AppData"));
    assert!(!second.contains("var/folders"));
    assert!(second.contains("<temp>"));
    assert!(second.contains("CLAUDE.md"));
    assert!(!second.contains("<root>/"));
    let kept = normalize_report(
        r#"{"file":"/repo/tmp/keep.yml","other":"/tmp/real/file.yml"}"#,
        &["/repo".to_string()],
    );
    assert!(kept.contains("tmp/keep.yml"), "{kept}");
    assert!(kept.contains("<temp>"), "{kept}");
    assert!(!kept.contains("/tmp/real"), "{kept}");
    assert!(!kept.contains("<root>/"), "{kept}");
    let windows_config = normalize_report(
        r#"{"file":"D:\\repo\\fixture\\snapshot-config.yml"}"#,
        &["D:/repo/fixture".to_string()],
    );
    let linux_config = normalize_report(
        r#"{"file":"snapshot-config.yml"}"#,
        &["/repo/fixture".to_string()],
    );
    assert_eq!(windows_config, linux_config, "{windows_config}");
    let missing = normalize_report(
        r#"{"message":"No such file or directory (os error 2)"}"#,
        &[],
    );
    let missing_file = normalize_report(
        r#"{"message":"The system cannot find the file specified. (os error 2)"}"#,
        &[],
    );
    let missing_path = normalize_report(
        r#"{"message":"The system cannot find the path specified. (os error 3)"}"#,
        &[],
    );
    assert_eq!(missing, missing_file);
    assert_eq!(missing, missing_path);
    assert!(missing.contains("<io-error>"));
    assert!(!missing.contains("os error"));
    let quoted = normalize_report(r#"{"message":"[tools\r\n"}"#, &[]);
    assert!(quoted.contains("[tools\\n"), "{quoted}");
    assert!(!quoted.contains("\\r"), "{quoted}");
    let rust_parse = normalize_report(
        r#"{"message":"cannot verify rust-no-inline-allows: cannot parse Rust: cannot parse string into token stream; repair source syntax so this check can verify the file"}"#,
        &[],
    );
    assert!(
        rust_parse.contains("cannot parse Rust: <rust-parse-error>; repair source syntax"),
        "{rust_parse}"
    );
    assert!(!rust_parse.contains("token stream"), "{rust_parse}");
}

#[test]
fn agents_md_max_size_json_matches_snapshot() {
    assert_saved_fixture(
        "agents_md_max_size",
        &[
            (
                "pass",
                rules_path("agents-md-max-size", "fixture", "pass"),
                rules_path("agents-md-max-size", "configs", "pass.yml"),
            ),
            (
                "fail",
                rules_path("agents-md-max-size", "fixture", "fail"),
                rules_path("agents-md-max-size", "configs", "fail.yml"),
            ),
            (
                "disabled",
                rules_path("agents-md-max-size", "fixture", "fail"),
                rules_path("agents-md-max-size", "configs", "disabled.yml"),
            ),
        ],
    );
}

fn stale_row(line: &str) -> serde_json::Value {
    serde_json::json!({"report": {"rules": [{
        "target": "stale-baseline",
        "message": "stale baseline entry for `parse` in `src/a.ts`: function no longer exists",
        "sourceLine": line,
    }]}})
}

#[test]
fn stale_row_on_the_line_of_its_entry_passes() {
    let row = r#"{ "file": "src/a.ts", "symbol": "parse", "max": 9 }"#;
    stale_rows::assert_stale_rows("row", &stale_row(row));
}

#[test]
#[should_panic(expected = "is not on the line of its entry")]
fn stale_row_on_a_neighboring_entry_of_the_file_fails() {
    let row = r#"{ "file": "src/a.ts", "symbol": "print", "max": 9 }"#;
    stale_rows::assert_stale_rows("row", &stale_row(row));
}
