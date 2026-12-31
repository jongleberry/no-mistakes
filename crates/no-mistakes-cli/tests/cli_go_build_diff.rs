use crate::common::{run, stdout};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn transition_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/go-build-plan/transition")
}

fn selected_tests(report: &serde_json::Value) -> Vec<String> {
    report["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["test_file"].as_str().unwrap().to_owned())
        .collect()
}

fn run_plan_diff(root: &Path, diff_args: &[&str]) -> serde_json::Value {
    let mut args = vec![
        "tests",
        "plan",
        "go",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
    ];
    args.extend_from_slice(diff_args);
    args.extend(["--format", "json"]);
    let out = run(&args);
    assert!(out.status.success(), "{out:?}");
    serde_json::from_str(&stdout(&out)).unwrap()
}

fn run_plan_diff_stdin(root: &Path, diff_path: &Path) -> serde_json::Value {
    let bytes = std::fs::read(diff_path).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "tests",
            "plan",
            "go",
            "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--diff-stdin",
            "--format",
            "json",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("no-mistakes should spawn");
    child.stdin.as_mut().unwrap().write_all(&bytes).unwrap();
    let out = child.wait_with_output().expect("no-mistakes should exit");
    assert!(out.status.success(), "{out:?}");
    serde_json::from_str(&stdout(&out)).unwrap()
}

#[test]
fn go_build_context_uses_diff_without_base_for_constraint_transitions() {
    let base_dir = transition_dir();
    let base = base_dir.join("base");
    let overlays = base_dir.join("overlays");
    let diffs = base_dir.join("diffs");

    // 1. Adding `//go:build wasm` to previously compiled non-test source via `--diff`.
    let src_excluded = crate::saved_fixture::materialize_path(&base);
    std::fs::copy(
        overlays.join("core_excluded.go"),
        src_excluded.path().join("pkg/core/core.go"),
    )
    .unwrap();
    let core_diff = diffs.join("core_excluded.diff");
    let report = run_plan_diff(
        src_excluded.path(),
        &["--diff", core_diff.to_str().unwrap()],
    );
    assert_eq!(report["fallback_triggered"], true, "{report}");
    assert_eq!(
        selected_tests(&report),
        vec!["pkg/core/core_test.go", "pkg/core/helper_test.go"],
        "{report}"
    );

    // Same edit supplied through `--diff-stdin` (no `--base`).
    let stdin_report = run_plan_diff_stdin(src_excluded.path(), &core_diff);
    assert_eq!(stdin_report["fallback_triggered"], true, "{stdin_report}");
    assert_eq!(
        selected_tests(&stdin_report),
        vec!["pkg/core/core_test.go", "pkg/core/helper_test.go"],
        "{stdin_report}"
    );

    // 2. Adding legacy `// +build integration` via `--diff-command` (no `--base`).
    let legacy_excluded = crate::saved_fixture::materialize_path(&base);
    std::fs::copy(
        overlays.join("core_legacy_build.go"),
        legacy_excluded.path().join("pkg/core/core.go"),
    )
    .unwrap();
    let legacy_diff = diffs.join("core_legacy_build.diff");
    let diff_cmd = format!("cat {}", legacy_diff.display());
    let report = run_plan_diff(legacy_excluded.path(), &["--diff-command", &diff_cmd]);
    assert_eq!(report["fallback_triggered"], true, "{report}");
    assert_eq!(
        selected_tests(&report),
        vec!["pkg/core/core_test.go", "pkg/core/helper_test.go"],
        "{report}"
    );

    // 3. Adding excluding constraint to previously compiled `*_test.go` via `--diff`.
    let helper_excluded = crate::saved_fixture::materialize_path(&base);
    std::fs::copy(
        overlays.join("helper_excluded_test.go"),
        helper_excluded.path().join("pkg/core/helper_test.go"),
    )
    .unwrap();
    let helper_diff = diffs.join("helper_excluded_test.diff");
    let report = run_plan_diff(
        helper_excluded.path(),
        &["--diff", helper_diff.to_str().unwrap()],
    );
    assert_eq!(report["fallback_triggered"], true, "{report}");
    assert_eq!(
        selected_tests(&report),
        vec!["pkg/core/core_test.go"],
        "{report}"
    );

    // 4. Editing body of an already-excluded file keeps it skipped.
    let wasm_edited = crate::saved_fixture::materialize_path(&base);
    std::fs::copy(
        overlays.join("wasm_edited.go"),
        wasm_edited.path().join("pkg/wasm/main.go"),
    )
    .unwrap();
    let wasm_diff = diffs.join("wasm_edited.diff");
    let report = run_plan_diff(wasm_edited.path(), &["--diff", wasm_diff.to_str().unwrap()]);
    assert_eq!(report["fallback_triggered"], false, "{report}");
    assert_eq!(selected_tests(&report), Vec::<String>::new(), "{report}");

    // 5. Newly added excluded file stays skipped.
    let wasm_added = crate::saved_fixture::materialize_path(&base);
    std::fs::copy(
        overlays.join("new_wasm.go"),
        wasm_added.path().join("pkg/wasm/extra.go"),
    )
    .unwrap();
    let new_diff = diffs.join("new_wasm.diff");
    let report = run_plan_diff(wasm_added.path(), &["--diff", new_diff.to_str().unwrap()]);
    assert_eq!(report["fallback_triggered"], false, "{report}");
    assert_eq!(selected_tests(&report), Vec::<String>::new(), "{report}");

    // 6. Hunkless/binary diff where prior constraint state cannot be told keeps fallback.
    let hunkless_diff = diffs.join("core_hunkless.diff");
    let report = run_plan_diff(
        src_excluded.path(),
        &["--diff", hunkless_diff.to_str().unwrap()],
    );
    assert_eq!(report["fallback_triggered"], true, "{report}");
    assert_eq!(
        selected_tests(&report),
        vec!["pkg/core/core_test.go", "pkg/core/helper_test.go"],
        "{report}"
    );
}
