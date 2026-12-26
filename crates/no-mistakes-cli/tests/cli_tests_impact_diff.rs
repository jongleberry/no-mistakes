use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
}

fn run(args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .output()
        .expect("no-mistakes should run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout should be utf8")
}

#[test]
fn test_plan_diff_file_finds_impacted_tests() {
    let root = fixture("tests-impact-diff");
    let diff_path = root.join("sample.diff");
    let output = run(&[
        "tests",
        "plan",
        "--root",
        root.to_str().unwrap(),
        "--diff",
        diff_path.to_str().unwrap(),
        "--json",
    ]);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected = plan["selected_tests"].as_array().unwrap();
    assert!(
        selected.iter().any(|t| t["test_file"] == "a.test.mts"),
        "should find a.test.mts via b.mts change: {selected:?}"
    );
}

#[test]
fn test_plan_diff_command_runs_and_parses() {
    let root = fixture("tests-impact-diff");
    let diff_path = root.join("sample.diff");
    let quoted_diff_path = diff_path.to_string_lossy().replace('\'', "'\\''");
    let cmd = format!("cat '{quoted_diff_path}'");
    let output = run(&[
        "tests",
        "plan",
        "--root",
        root.to_str().unwrap(),
        "--diff-command",
        &cmd,
        "--json",
    ]);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected = plan["selected_tests"].as_array().unwrap();
    assert!(
        selected.iter().any(|t| t["test_file"] == "a.test.mts"),
        "should find a.test.mts: {selected:?}"
    );
}

const SAMPLE_DIFF: &str =
    include_str!("../../../test-cases/codebase-analysis/tests-impact-diff/fixture/sample.diff");

fn plan_from_stdin(diff: &[u8]) -> Output {
    let mut child = Command::new(bin())
        .args(["tests", "plan", "--root"])
        .arg(fixture("tests-impact-diff"))
        .args(["--diff-stdin", "--json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    child.stdin.take().unwrap().write_all(diff).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn test_plan_rejects_missing_first_git_header() {
    let (_, truncated) = SAMPLE_DIFF.split_once('\n').unwrap();
    let deletion =
        include_str!("../../../test-cases/codebase-analysis/tests-impact-diff/fixture/delete.diff");
    let paths = SAMPLE_DIFF.find("--- ").unwrap();
    let hunk = SAMPLE_DIFF.find("@@ ").unwrap();
    let multi = format!("{truncated}{deletion}");
    for diff in [&SAMPLE_DIFF[paths..], &SAMPLE_DIFF[hunk..], &multi] {
        let output = plan_from_stdin(diff.as_bytes());
        assert_eq!(output.status.code(), Some(2), "{diff}");
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("diff --git"));
    }
}

#[test]
fn test_plan_rejects_orphan_hunk_and_header_sections_before_git_block() {
    let root = fixture("tests-impact-diff");
    let patches_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/tests-impact-diff/patches");
    for name in [
        "truncated-first-hunk-multi-file.diff",
        "truncated-first-header-multi-file.diff",
        "truncated-first-mode-multi-file.diff",
        "format-patch-truncated-after-sep.patch",
        "format-patch-truncated-deletes-dashes.patch",
        "combined-merge-before-git.diff",
    ] {
        let patch_path = patches_dir.join(name);
        let output = run(&[
            "tests",
            "plan",
            "--root",
            root.to_str().unwrap(),
            "--diff",
            patch_path.to_str().unwrap(),
            "--json",
        ]);
        assert_eq!(output.status.code(), Some(2), "{name}");
        assert!(output.stdout.is_empty(), "{name}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("diff --git"),
            "{name}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn test_plan_accepts_format_patch_and_commit_message_quoted_headers() {
    let root = fixture("tests-impact-diff");
    let patches_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/tests-impact-diff/patches");
    for name in [
        "format-patch-quoted-headers.patch",
        "format-patch-quoted-headers-no-sep.patch",
        "format-patch-no-stat-quoted-hunk.patch",
    ] {
        let patch_path = patches_dir.join(name);
        let output = run(&[
            "tests",
            "plan",
            "--root",
            root.to_str().unwrap(),
            "--diff",
            patch_path.to_str().unwrap(),
            "--json",
        ]);
        assert!(
            output.status.success(),
            "{name} stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = plan["selected_tests"].as_array().unwrap();
        assert!(
            selected.iter().any(|t| t["test_file"] == "a.test.mts"),
            "{name} should find a.test.mts: {selected:?}"
        );
    }
}

#[test]
fn test_plan_diff_stdin_parses() {
    let output = plan_from_stdin(SAMPLE_DIFF.as_bytes());
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected = plan["selected_tests"].as_array().unwrap();
    assert!(
        selected.iter().any(|t| t["test_file"] == "a.test.mts"),
        "should find a.test.mts: {selected:?}"
    );
}

#[test]
fn test_plan_diff_deleted_file_emits_warning() {
    let root = fixture("tests-impact-diff");
    let diff_path = root.join("delete.diff");
    let output = run(&[
        "tests",
        "plan",
        "--root",
        root.to_str().unwrap(),
        "--diff",
        diff_path.to_str().unwrap(),
        "--json",
    ]);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let warnings = plan["warnings"].as_array().unwrap();
    assert!(
        warnings
            .iter()
            .any(|w| w["type"] == "deleted-file" && w["file"] == "deleted-route.mts"),
        "should have deleted-file warning: {warnings:?}"
    );
}

#[test]
fn test_plan_no_input_returns_empty() {
    let root = fixture("tests-impact-diff");
    let output = run(&["tests", "plan", "--root", root.to_str().unwrap(), "--json"]);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected = plan["selected_tests"].as_array().unwrap();
    assert!(selected.is_empty(), "no input should produce empty plan");
}

#[test]
fn test_plan_entrypoint_flag_works() {
    let root = fixture("tests-impact-diff");
    let output = run(&[
        "tests",
        "plan",
        "--root",
        root.to_str().unwrap(),
        "--entrypoint",
        "c.mts",
        "--json",
    ]);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected = plan["selected_tests"].as_array().unwrap();
    assert!(
        selected.iter().any(|t| t["test_file"] == "a.test.mts"),
        "entrypoint c.mts should find a.test.mts: {selected:?}"
    );
}

#[test]
fn test_plan_changed_file_explicit_still_works() {
    let root = fixture("tests-impact-diff");
    let output = run(&[
        "tests",
        "plan",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "c.mts",
        "--json",
    ]);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected = plan["selected_tests"].as_array().unwrap();
    assert!(
        selected.iter().any(|t| t["test_file"] == "a.test.mts"),
        "changed-file c.mts should find a.test.mts: {selected:?}"
    );
}
