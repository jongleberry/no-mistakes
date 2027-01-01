use super::{planned_tests, run, saved};
use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn fixture() -> std::path::PathBuf {
    saved("glide-worker-impact")
}

fn plan(root: &Path, runner: &str, changed: &str) -> Value {
    run(
        root,
        &[
            "tests",
            "plan",
            runner,
            "--full-suite-threshold=off",
            "--changed-file",
            changed,
        ],
    )
}

fn diff_plan(root: &Path, diff: &str) -> Value {
    diff_plan_runner(root, diff, Some("vitest"))
}

fn diff_plan_runner(root: &Path, diff: &str, runner: Option<&str>) -> Value {
    let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    command.args(["--lock-timeout", "0", "tests", "plan"]);
    if let Some(runner) = runner {
        command.arg(runner);
    }
    let output = command
        .args(["--full-suite-threshold=off", "--root"])
        .arg(root)
        .args(["--diff-stdin", "--format", "json"])
        .stdin(std::fs::File::open(root.join(diff)).unwrap())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "diff={diff} stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn assert_vitest_plan(changed: &str, expected: &[&str]) {
    for runner in ["vitest", "jest", "bun"] {
        let report = plan(&fixture(), runner, changed);
        assert_eq!(report["fallback_triggered"], false, "{runner} {report}");
        assert_eq!(planned_tests(&report), expected, "{runner} {changed}");
    }
}

#[test]
fn glide_worker_impact_selects_enqueue_tests_precisely() {
    assert_vitest_plan(
        "src/own-worker.ts",
        &[
            "src/add.test.ts",
            "src/bulk.test.ts",
            "src/flow.test.ts",
            "src/scheduler.test.ts",
            "src/wait.test.ts",
        ],
    );
    assert_vitest_plan("src/beta-worker.ts", &["src/beta.test.ts"]);
    assert_vitest_plan("src/namespace-worker.ts", &["src/flow.test.ts"]);

    let report = plan(&fixture(), "vitest", "src/own-worker.ts");
    let reason = report["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|test| test["reasons"].as_array().unwrap())
        .find(|reason| reason["via"].as_array().unwrap()[0] == "queue")
        .unwrap_or_else(|| panic!("missing queue reason: {report}"));
    assert!(
        reason["path"]
            .as_array()
            .unwrap()
            .iter()
            .any(|node| node.as_str().unwrap().contains("#alpha:")),
        "{reason}"
    );
}

#[test]
fn glide_processor_files_and_dependencies_select_their_enqueue_tests() {
    for (changed, expected) in [
        ("src/imported-worker.ts", &["src/imported.test.ts"][..]),
        ("src/imported-processor.ts", &["src/imported.test.ts"][..]),
        ("src/processor-helper.ts", &["src/imported.test.ts"][..]),
        ("src/path-worker.ts", &["src/path.test.ts"][..]),
        ("src/path-processor.ts", &["src/path.test.ts"][..]),
    ] {
        assert_vitest_plan(changed, expected);
    }
}

#[test]
fn glide_worker_impact_reaches_a_playwright_test_through_an_http_handler() {
    let report = plan(&fixture(), "playwright", "src/own-worker.ts");
    assert_eq!(planned_tests(&report), ["e2e/enqueue.spec.ts"], "{report}");
    let reasons = report["selected_tests"][0]["reasons"].as_array().unwrap();
    assert!(
        reasons.iter().any(|reason| reason["via"]
            .as_array()
            .unwrap()
            .iter()
            .any(|via| via == "queue")),
        "{report}"
    );
}

#[test]
fn glide_worker_impact_enters_impacted_checks_test_selection() {
    let report = run(
        &fixture(),
        &["impacted-checks", "src/own-worker.ts", "--timeout", "0"],
    );
    let files: Vec<&str> = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|check| check["kind"] == "test")
        .flat_map(|check| check["files"].as_array().unwrap().iter())
        .map(|file| file.as_str().unwrap())
        .collect();
    assert!(files.contains(&"e2e/enqueue.spec.ts"), "{report}");
    assert!(files.contains(&"src/add.test.ts"), "{report}");
    assert!(
        !report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|check| check["kind"] == "generic"),
        "{report}"
    );
}

#[test]
fn glide_processor_dependency_reaches_a_playwright_test_through_an_unchanged_worker() {
    let report = plan(&fixture(), "playwright", "src/http-helper.ts");
    assert_eq!(planned_tests(&report), ["e2e/enqueue.spec.ts"], "{report}");
}

#[test]
fn bullmq_worker_impact_remains_unselected_without_queue_configuration() {
    let report = plan(&fixture(), "vitest", "src/bullmq-worker.ts");
    assert_eq!(planned_tests(&report), Vec::<&str>::new(), "{report}");
}

#[test]
fn removed_dispatch_in_a_diff_keeps_the_removed_jobs_tests() {
    let report = diff_plan(&fixture(), "dispatch-worker.diff");
    assert_eq!(planned_tests(&report), ["src/legacy.test.ts"], "{report}");
}

#[test]
fn stale_diff_context_still_keeps_visible_removed_dispatch() {
    let copy = crate::saved_fixture::materialize_path(&fixture());
    let worker = copy.path().join("src/dispatch-worker.ts");
    let source = std::fs::read_to_string(&worker).unwrap();
    std::fs::write(
        &worker,
        source.replacen(
            "import { Worker } from \"glide-mq\";",
            "import { Worker } from \"glide-mq\"; // checkout edit",
            1,
        ),
    )
    .unwrap();
    let report = diff_plan(copy.path(), "dispatch-worker.diff");
    assert_eq!(planned_tests(&report), ["src/legacy.test.ts"], "{report}");
}

#[test]
fn queue_projection_keeps_both_processor_jobs_even_with_partial_context() {
    for diff in ["legacy-imported-processor.diff", "partial-processor.diff"] {
        let report = diff_plan(&fixture(), diff);
        assert_eq!(
            planned_tests(&report),
            [
                "src/processor-legacy.test.ts",
                "src/processor-replacement.test.ts"
            ],
            "{diff} {report}"
        );
    }
}

#[test]
fn queue_projection_resolves_new_queue_exports_and_workers_together() {
    let report = diff_plan(&fixture(), "reports.diff");
    assert_eq!(planned_tests(&report), ["src/print.test.ts"]);
    // The queue definition also reaches this test via an ordinary import.
    assert!(
        report["selected_tests"][0]["reasons"]
            .as_array()
            .unwrap()
            .iter()
            .any(|reason| {
                reason["changed_file"] == "src/print-worker.ts" && reason["via"][0] == "queue"
            }),
        "{report}"
    );
}

#[test]
fn queue_projection_keeps_the_second_worker_connected_to_the_producer() {
    let root = saved("configured-worker-impact");
    let report = plan(&root, "vitest", "src/unknown.ts");
    assert_eq!(planned_tests(&report), ["src/send.test.ts"], "{report}");
}

#[test]
fn queue_projection_preserves_configured_generic_entrypoints() {
    let report = run(
        &saved("dynamic-planning"),
        &["impacted-checks", "src/send-worker.ts", "--timeout", "0"],
    );
    assert!(
        report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|check| check["kind"] == "generic"),
        "{report}"
    );
}

#[test]
fn deleted_worker_diff_keeps_its_enqueue_tests() {
    let copy = crate::saved_fixture::materialize_path(&fixture());
    std::fs::remove_file(copy.path().join("src/deleted-worker.ts")).unwrap();
    let report = diff_plan(copy.path(), "deleted-worker.diff");
    assert_eq!(planned_tests(&report), ["src/deleted.test.ts"], "{report}");
}

#[test]
fn deleted_worker_diff_keeps_its_enqueue_tests_without_a_runner() {
    let copy = crate::saved_fixture::materialize_path(&fixture());
    std::fs::remove_file(copy.path().join("src/deleted-worker.ts")).unwrap();
    let report = diff_plan_runner(copy.path(), "deleted-worker.diff", None);
    assert_eq!(planned_tests(&report), ["src/deleted.test.ts"], "{report}");
}

#[test]
fn deleted_commonjs_worker_diff_keeps_its_enqueue_tests() {
    let copy = crate::saved_fixture::materialize_path(&fixture());
    std::fs::remove_file(copy.path().join("src/commonjs-deleted-worker.js")).unwrap();
    let report = diff_plan(copy.path(), "commonjs-deleted-worker.diff");
    assert_eq!(
        planned_tests(&report),
        ["src/commonjs-deleted.test.ts"],
        "{report}"
    );
}

#[test]
fn imported_queue_name_preimage_keeps_its_enqueue_tests() {
    let report = diff_plan(&fixture(), "imported-queue-worker.diff");
    assert_eq!(
        planned_tests(&report),
        ["src/imported-queue.test.ts"],
        "{report}"
    );
}

#[test]
fn renamed_worker_diff_uses_the_new_worker_file() {
    let report = diff_plan(&fixture(), "rename-worker.diff");
    assert_eq!(planned_tests(&report), ["src/renamed.test.ts"], "{report}");
}

#[test]
fn deleted_worker_base_head_diff_keeps_its_enqueue_tests() {
    let copy = crate::saved_fixture::materialize_path(&fixture());
    let root = copy.path();
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .args(args)
            .current_dir(root)
            .output()
            .unwrap();
        assert!(output.status.success(), "{args:?} {output:?}");
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["config", "user.email", "test@test.com"]);
    git(&["config", "user.name", "Test"]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "initial"]);
    std::fs::remove_file(root.join("src/deleted-worker.ts")).unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "delete worker"]);

    let report = run(
        root,
        &[
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--base",
            "HEAD~1",
            "--head",
            "HEAD",
        ],
    );
    assert_eq!(planned_tests(&report), ["src/deleted.test.ts"], "{report}");
}

fn removed_side_warnings(report: &Value) -> Vec<&str> {
    report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|warning| {
            warning["type"] == "unreadable-source"
                && warning["message"].as_str().unwrap().contains("enqueue")
        })
        .map(|warning| warning["file"].as_str().unwrap())
        .collect()
}

#[test]
fn removed_side_warns_for_irreversible_worker_deletion() {
    for runner in [Some("vitest"), None] {
        let report = diff_plan_runner(&fixture(), "irreversible-worker.diff", runner);
        assert_eq!(
            removed_side_warnings(&report),
            ["src/old-worker.ts"],
            "{report}"
        );
    }
}

#[test]
fn removed_side_warns_for_each_broken_worker_and_keeps_recovered_jobs() {
    let report = diff_plan(&fixture(), "broken-workers.diff");
    assert_eq!(
        removed_side_warnings(&report),
        ["src/broken-worker.ts", "src/recovered-worker.js"],
        "{report}"
    );
    assert_eq!(planned_tests(&report), ["src/deleted.test.ts"], "{report}");
}

#[test]
fn removed_side_stays_quiet_for_readable_or_inapplicable_changes() {
    let report = diff_plan(&fixture(), "ordinary-deletions.diff");
    assert!(removed_side_warnings(&report).is_empty(), "{report}");
}

#[test]
fn removed_side_warns_for_hunkless_edits_including_binary_renames() {
    for (diff, path) in [
        ("binary-worker.diff", "src/dispatch-worker.ts"),
        ("binary-mode.diff", "src/dispatch-worker.ts"),
        ("indexed-mode.diff", "src/dispatch-worker.ts"),
        ("binary-rename.diff", "src/rename-worker.ts"),
        ("binary-patch.diff", "src/rename-worker.ts"),
    ] {
        let report = diff_plan(&fixture(), diff);
        assert_eq!(removed_side_warnings(&report), [path], "{diff}: {report}");
        if path == "src/dispatch-worker.ts" {
            assert!(
                planned_tests(&report).contains(&"src/legacy.test.ts"),
                "{diff}: {report}"
            );
        }
    }
}

#[test]
fn removed_side_warns_for_a_parseable_fragment_and_keeps_its_dispatch() {
    let report = diff_plan(&fixture(), "truncated-worker.diff");
    assert_eq!(
        removed_side_warnings(&report),
        ["src/dispatch-worker.ts"],
        "{report}"
    );
    assert_eq!(planned_tests(&report), ["src/legacy.test.ts"], "{report}");
}

#[test]
fn removed_side_widens_live_worker_when_fragment_has_no_registration() {
    let report = diff_plan(&fixture(), "handler-body-worker.diff");
    let binary = diff_plan(&fixture(), "binary-worker.diff");
    assert_eq!(
        removed_side_warnings(&report),
        ["src/dispatch-worker.ts"],
        "{report}"
    );
    assert_eq!(planned_tests(&report), planned_tests(&binary), "{report}");
    assert!(
        planned_tests(&report).contains(&"src/legacy.test.ts"),
        "{report}"
    );
    assert!(
        planned_tests(&report).contains(&"src/add.test.ts"),
        "{report}"
    );
}

#[test]
fn removed_side_keeps_exported_processor_and_widens_live_worker() {
    let report = diff_plan(&fixture(), "dual-worker-fragment.diff");
    assert_eq!(
        removed_side_warnings(&report),
        ["src/dual-worker.ts"],
        "{report}"
    );
    assert_eq!(
        planned_tests(&report),
        [
            "src/dual-own.test.ts",
            "src/dual-shared-legacy.test.ts",
            "src/dual-shared-live.test.ts",
        ],
        "{report}"
    );
}

#[test]
fn removed_side_widens_unreadable_workers_that_use_imported_processors() {
    let binary = diff_plan(&fixture(), "binary-worker.diff");
    for (diff, path) in [
        (
            "binary-imported-worker.diff",
            "src/legacy-imported-worker.ts",
        ),
        ("binary-path-worker.diff", "src/path-worker.ts"),
    ] {
        let report = diff_plan(&fixture(), diff);
        assert_eq!(removed_side_warnings(&report), [path], "{diff}: {report}");
        assert_eq!(
            planned_tests(&report),
            planned_tests(&binary),
            "{diff}: {report}"
        );
    }
}

#[test]
fn removed_side_keeps_readable_changes_quiet_and_targeted() {
    for (diff, expected) in [
        ("dispatch-worker.diff", vec!["src/legacy.test.ts"]),
        (
            "dual-worker.diff",
            vec![
                "src/dual-shared-legacy.test.ts",
                "src/dual-shared-live.test.ts",
            ],
        ),
        ("rename-worker.diff", vec!["src/renamed.test.ts"]),
        ("worker-mode.diff", vec![]),
        ("empty-worker.diff", vec![]),
    ] {
        let report = diff_plan(&fixture(), diff);
        assert!(
            removed_side_warnings(&report).is_empty(),
            "{diff}: {report}"
        );
        assert_eq!(planned_tests(&report), expected, "{diff}: {report}");
        assert_eq!(report["fallback_triggered"], false, "{diff}: {report}");
    }
}

#[path = "worker_impact/renames.rs"]
mod renames;
#[path = "returned_options.rs"]
mod returned_options;
