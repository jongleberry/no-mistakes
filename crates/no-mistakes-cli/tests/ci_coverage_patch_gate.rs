//! Real-CLI contract tests for `.github/scripts/check-coverage-patch.sh`.
#![cfg(unix)]

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("canonicalize repository root")
}

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_OBJECT_DIRECTORY")
        .env_remove("GIT_ALTERNATE_OBJECT_DIRECTORIES")
        .output()
        .expect("run git");
    assert!(
        output.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .expect("git stdout utf8")
        .trim()
        .to_owned()
}

fn prepare_gate_repo(
    changed_files: &[&str],
    rename_mod_list: bool,
    rust_report: &str,
) -> (tempfile::TempDir, PathBuf, String) {
    let source_root = repo_root();
    let fixture = source_root.join(".github/scripts/fixtures/coverage-patch-gate");
    let temp = crate::saved_fixture::materialize_path(&fixture.join("base"));
    let root = temp.path().canonicalize().expect("canonicalize temp repo");

    std::fs::create_dir(root.join(".github")).expect("create .github");
    std::fs::copy(
        source_root.join(".github/coverage-patch.yml"),
        root.join(".github/coverage-patch.yml"),
    )
    .expect("copy coverage-patch.yml");
    std::fs::copy(
        source_root.join(".crap-baseline.json"),
        root.join(".crap-baseline.json"),
    )
    .expect("copy .crap-baseline.json");
    std::fs::copy(
        source_root.join(".complexity-baseline.json"),
        root.join(".complexity-baseline.json"),
    )
    .expect("copy .complexity-baseline.json");

    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["config", "user.email", "ci@example.test"]);
    git(&root, &["config", "user.name", "CI"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "base"]);
    let base = git(&root, &["rev-parse", "HEAD"]);

    git(&root, &["checkout", "-q", "-b", "pr"]);
    for rel in changed_files {
        std::fs::copy(fixture.join("change").join(rel), root.join(rel))
            .unwrap_or_else(|error| panic!("copy changed fixture {rel}: {error}"));
    }
    if rename_mod_list {
        git(
            &root,
            &[
                "mv",
                "crates/demo/src/mod_list.rs",
                "crates/demo/src/mod_renamed.rs",
            ],
        );
    }
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "change"]);

    git(&root, &["checkout", "-q", "-b", "merge", &base]);
    git(&root, &["merge", "-q", "--no-ff", "-m", "merge", "pr"]);

    let patch_dir = root.join(".coverage-patch");
    std::fs::create_dir(&patch_dir).expect("create .coverage-patch");
    std::fs::create_dir(patch_dir.join("javascript")).expect("create javascript dir");
    std::fs::create_dir(patch_dir.join("scripts")).expect("create scripts dir");
    std::fs::create_dir(patch_dir.join("rust")).expect("create rust dir");
    std::fs::create_dir(patch_dir.join("runtime")).expect("create runtime dir");
    for shard in 1..=2 {
        std::fs::copy(
            fixture.join("reports/javascript.lcov"),
            patch_dir.join(format!("javascript/lcov-{shard}.info")),
        )
        .expect("copy javascript.lcov");
    }
    std::fs::copy(
        fixture.join("reports/scripts.lcov"),
        patch_dir.join("scripts/lcov.info"),
    )
    .expect("copy scripts.lcov");
    std::fs::copy(
        fixture.join("reports").join(rust_report),
        patch_dir.join("rust/lcov.info"),
    )
    .expect("copy rust lcov");
    std::fs::copy(
        fixture.join("reports/tests-dir.lcov"),
        patch_dir.join("rust/tests-dir.lcov"),
    )
    .expect("copy tests-dir.lcov");
    std::fs::copy(
        env!("CARGO_BIN_EXE_no-mistakes"),
        patch_dir.join("runtime/no-mistakes"),
    )
    .expect("copy built no-mistakes binary");

    (temp, root, base)
}

fn run_gate(root: &Path, tests_dir_required: bool) -> Output {
    run_gate_with_native(root, tests_dir_required, false)
}

fn run_gate_with_native(root: &Path, tests_dir_required: bool, native_required: bool) -> Output {
    let script = repo_root().join(".github/scripts/check-coverage-patch.sh");
    let mut cmd = Command::new("bash");
    cmd.arg(&script)
        .current_dir(root)
        .env_remove("PWD")
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_OBJECT_DIRECTORY")
        .env_remove("GIT_ALTERNATE_OBJECT_DIRECTORIES")
        .env("GITHUB_EVENT_NAME", "pull_request")
        .env(
            "GITHUB_STEP_SUMMARY",
            root.join(".coverage-patch/summary.md"),
        )
        .env("RUST_REQUIRED", "true")
        .env("RUST_TESTS_DIR_REQUIRED", tests_dir_required.to_string())
        .env("WINDOWS_REQUIRED", native_required.to_string())
        .env("MACOS_REQUIRED", native_required.to_string())
        .env(
            "CARGO_BIN_EXE_no-mistakes",
            env!("CARGO_BIN_EXE_no-mistakes"),
        );
    cmd.output().expect("run check-coverage-patch.sh")
}

fn parse_report(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "invalid JSON stdout ({error}):\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

fn assert_only_empty_test_selector(report: &Value) {
    // The fixture has only production Rust files. The gate's separate
    // complexity application for test files therefore has no inputs.
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{report}");
    assert!(warnings[0]
        .as_str()
        .unwrap()
        .starts_with("complexity: include "));
}

#[test]
fn declaration_only_rust_changes_pass_real_cli() {
    let (_temp, root, base) = prepare_gate_repo(
        &[
            "crates/demo/src/lib.rs",
            "crates/demo/src/traits.rs",
            "crates/demo/src/types.rs",
        ],
        true,
        "rust.lcov",
    );

    let output = run_gate(&root, true);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "stderr: {stderr}");
    assert_eq!(
        git(&root, &["rev-parse", "refs/no-mistakes/coverage-base"]),
        base
    );

    let merged = std::fs::read_to_string(root.join(".coverage-patch/merged.lcov"))
        .expect("read merged.lcov");
    for file in ["lib.rs", "mod_renamed.rs", "traits.rs", "types.rs"] {
        let record = format!(
            "SF:{}/crates/demo/src/{file}\nend_of_record",
            root.display()
        );
        assert!(
            merged.contains(&record),
            "missing empty SF record for {file} in:\n{merged}"
        );
    }

    let report = parse_report(&output);
    assert_eq!(report["rules"], serde_json::json!([]), "{report}");
    assert_only_empty_test_selector(&report);
    assert!(report.get("incomplete").is_none(), "{report}");
    assert!(
        !stderr.contains("Changed-line coverage failures:"),
        "passing run must not emit failure header:\n{stderr}"
    );
}

#[test]
fn uncovered_changed_rust_line_exits_one_with_real_cli() {
    let (_temp, root, _base) =
        prepare_gate_repo(&["crates/demo/src/body.rs"], false, "rust-uncovered.lcov");

    let output = run_gate(&root, false);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "stderr: {stderr}");

    let merged = std::fs::read_to_string(root.join(".coverage-patch/merged.lcov"))
        .expect("read merged.lcov");
    let synthesized = format!(
        "SF:{}/crates/demo/src/body.rs\nend_of_record",
        root.display()
    );
    assert!(
        !merged.contains(&synthesized),
        "executable file must not receive an empty SF record:\n{merged}"
    );

    let report = parse_report(&output);
    assert_only_empty_test_selector(&report);
    assert!(report.get("incomplete").is_none(), "{report}");
    let findings = report["rules"].as_array().expect("rules array");
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["rule"], "coverage-patch");
    assert_eq!(findings[0]["file"], "crates/demo/src/body.rs");
    assert_eq!(findings[0]["line"], 2);
    assert_eq!(findings[0]["target"], "uncovered-lines");
    assert_eq!(findings[0]["uncoveredLines"], serde_json::json!([2]));

    assert!(
        stderr.contains("Changed-line coverage failures:"),
        "summary header missing from stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("- [coverage-patch] crates/demo/src/body.rs: line(s) 2 ("),
        "uncovered line summary missing from stderr:\n{stderr}"
    );
    assert!(
        stderr.contains(
            "::error file=crates/demo/src/body.rs,line=2,title=coverage-patch::crates/demo/src/body.rs:2: test line 2: "
        ),
        "annotation missing from stderr:\n{stderr}"
    );
    let summary = std::fs::read_to_string(root.join(".coverage-patch/summary.md"))
        .expect("read step summary");
    assert!(
        summary.contains("| `crates/demo/src/body.rs` | 2 |"),
        "{summary}"
    );
}

#[test]
fn unrecorded_executable_rust_files_exit_one_as_unanalyzable_with_real_cli() {
    let (_temp, root, _base) = prepare_gate_repo(
        &[
            "crates/demo/src/lib.rs",
            "crates/demo/src/traits.rs",
            "crates/demo/src/types.rs",
            "crates/demo/src/array_return.rs",
            "crates/demo/src/body.rs",
            "crates/demo/src/nested_array.rs",
            "crates/demo/src/raw_ident.rs",
        ],
        true,
        "rust.lcov",
    );

    let output = run_gate(&root, true);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "stderr: {stderr}");

    let report = parse_report(&output);
    assert_only_empty_test_selector(&report);
    assert!(report.get("incomplete").is_none(), "{report}");
    let findings = report["rules"].as_array().expect("rules array");
    let mut actual: Vec<_> = findings
        .iter()
        .map(|finding| {
            assert_eq!(finding["rule"], "coverage-patch", "{finding}");
            (
                finding["file"].as_str().expect("file string"),
                finding["target"].as_str().expect("target string"),
            )
        })
        .collect();
    actual.sort_unstable();
    assert_eq!(
        actual,
        [
            ("crates/demo/src/array_return.rs", "unanalyzable"),
            ("crates/demo/src/body.rs", "unanalyzable"),
            ("crates/demo/src/nested_array.rs", "unanalyzable"),
            ("crates/demo/src/raw_ident.rs", "unanalyzable"),
        ],
        "{report}"
    );
}

#[test]
fn fully_covered_but_complex_changed_function_fails_crap_with_real_cli() {
    let (_temp, root, _base) =
        prepare_gate_repo(&["crates/demo/src/branchy.rs"], false, "rust-branchy.lcov");

    let output = run_gate(&root, false);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "stderr: {stderr}");

    let report = parse_report(&output);
    let findings = report["rules"].as_array().expect("rules array");
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["rule"], "crap");
    assert_eq!(findings[0]["file"], "crates/demo/src/branchy.rs");
    assert!(
        findings[0]["message"]
            .as_str()
            .is_some_and(|message| message.contains("CRAP score 32.00")),
        "{report}"
    );
    assert!(
        stderr.contains("Changed-line coverage failures:"),
        "summary header missing from stderr:\n{stderr}"
    );
    assert!(
        stderr.contains(
            "- [crap] crates/demo/src/branchy.rs:1: function `branchy` has CRAP score 32.00"
        ),
        "CRAP summary missing from stderr:\n{stderr}"
    );
    assert!(
        stderr.contains(
            "::error file=crates/demo/src/branchy.rs,line=1,title=crap::crates/demo/src/branchy.rs:1: function `branchy` has CRAP score 32.00"
        ),
        "CRAP annotation missing from stderr:\n{stderr}"
    );
    let summary = std::fs::read_to_string(root.join(".coverage-patch/summary.md"))
        .expect("read step summary");
    assert!(
        summary.contains("| `crates/demo/src/branchy.rs` | [crap] line 1:"),
        "{summary}"
    );
}

#[test]
fn function_without_lcov_has_no_crap_score_and_only_coverage_patch_fails() {
    let (_temp, root, _base) = prepare_gate_repo(
        &[
            "crates/demo/src/unknown_complex.rs",
            "crates/demo/src/unknown_simple.rs",
        ],
        false,
        "rust.lcov",
    );

    let output = run_gate(&root, false);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "stderr: {stderr}");

    let report = parse_report(&output);
    let mut actual: Vec<_> = report["rules"]
        .as_array()
        .expect("rules array")
        .iter()
        .map(|finding| {
            (
                finding["rule"].as_str().expect("rule string"),
                finding["file"].as_str().expect("file string"),
                finding["target"].as_str().expect("target string"),
            )
        })
        .collect();
    actual.sort_unstable();
    assert_eq!(
        actual,
        [
            (
                "coverage-patch",
                "crates/demo/src/unknown_complex.rs",
                "unanalyzable"
            ),
            (
                "coverage-patch",
                "crates/demo/src/unknown_simple.rs",
                "unanalyzable"
            ),
        ],
        "{report}"
    );
}

#[test]
fn native_windows_and_macos_lcov_merge_and_recognize_repo_relative_paths() {
    let (_temp, root, _base) =
        prepare_gate_repo(&["crates/demo/src/unknown_simple.rs"], false, "rust.lcov");
    let reports = repo_root().join(".github/scripts/fixtures/coverage-patch-gate/reports");
    let patch_dir = root.join(".coverage-patch");
    for os in ["native-windows", "native-macos"] {
        let dir = patch_dir.join(os);
        std::fs::create_dir(&dir).expect("create native os dir");
        std::fs::create_dir(dir.join("rust")).expect("create native rust dir");
        std::fs::create_dir(dir.join("api")).expect("create native api dir");
    }
    for (src, dest) in [
        ("native-windows-rust.lcov", "native-windows/rust/lcov.info"),
        ("native-windows-api.lcov", "native-windows/api/lcov.info"),
        ("native-macos-rust.lcov", "native-macos/rust/lcov.info"),
        ("native-macos-api.lcov", "native-macos/api/lcov.info"),
    ] {
        std::fs::copy(reports.join(src), patch_dir.join(dest)).expect("copy native lcov fixture");
    }

    let output = run_gate_with_native(&root, false, true);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "stderr: {stderr}");

    let merged = std::fs::read_to_string(patch_dir.join("merged.lcov")).expect("read merged.lcov");
    assert!(
        merged.contains("SF:crates/demo/src/unknown_simple.rs\n"),
        "{merged}"
    );
    let synthesized = format!(
        "SF:{}/crates/demo/src/unknown_simple.rs\nend_of_record",
        root.display()
    );
    assert!(
        !merged.contains(&synthesized),
        "repo-relative record must not synthesize empty SF"
    );

    let report = parse_report(&output);
    assert_eq!(report["rules"], serde_json::json!([]), "{report}");
    assert_only_empty_test_selector(&report);
    assert!(report.get("incomplete").is_none(), "{report}");
    assert!(
        !stderr.contains("Changed-line coverage failures:"),
        "passing run must not emit failure header:\n{stderr}"
    );
}
