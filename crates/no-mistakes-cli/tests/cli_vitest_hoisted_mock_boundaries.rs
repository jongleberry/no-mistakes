// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-hoisted-mock-boundaries")
}

fn deleted_diff_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-hoisted-mock-boundaries-deleted.diff")
}

fn deleted_queue_worker_fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-mock-deleted-queue-worker")
}

fn plan_vitest(root: &Path, extra_args: &[&str]) -> serde_json::Value {
    let mut args = vec![
        "tests",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "--full-suite-threshold",
        "off",
    ];
    args.extend_from_slice(extra_args);
    let output = Command::new(bin())
        .args(args)
        .output()
        .expect("run no-mistakes tests plan vitest");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("parse plan JSON")
}

fn selected_files(plan: &serde_json::Value) -> Vec<String> {
    let mut files: Vec<String> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["test_file"].as_str().unwrap().to_string())
        .collect();
    files.sort();
    files
}

#[test]
fn narrows_vitest_plans_around_proven_full_hoisted_mocks() {
    let root = fixture_dir();
    let plan = plan_vitest(&root, &["--changed-file", "src/client.ts"]);
    let selected = selected_files(&plan);

    for dropped in [
        "tests/unit/alt-unmocked.test.ts",
        "tests/unit/fully-mocked-via-setup.test.ts",
        "tests/unit/helper-mock-import.test.ts",
        "tests/unmocked/fully-mocked-direct.test.ts",
    ] {
        assert!(
            !selected.iter().any(|file| file == dropped),
            "expected mocked test `{dropped}` to be excluded, got {selected:?}"
        );
    }

    for kept in [
        "tests/global/uses-global-setup.test.ts",
        "tests/setup-bypass/override.test.ts",
        "tests/setup-global-bypass/direct-import.test.ts",
        "tests/setup-global-bypass/direct-mock.test.ts",
        "tests/shared/shared-multi-project.test.ts",
        "tests/unit/helper-import-actual.test.ts",
        "tests/unit/partial-mock-override.test.ts",
        "tests/unit/reset-modules.test.ts",
        "tests/unit/resource-read.test.ts",
        "tests/unit/types.test-d.ts",
        "tests/unit/unmock-override.test.ts",
        "tests/unmocked/conditional-mock.test.ts",
        "tests/unmocked/real-direct.test.ts",
        "tests/unmocked/shadowed-vi.test.ts",
    ] {
        assert!(
            selected.iter().any(|file| file == kept),
            "expected unmocked/uncertain test `{kept}` to remain selected, got {selected:?}"
        );
    }
}

#[test]
fn keeps_alternate_unmocked_path_when_transport_changes() {
    let root = fixture_dir();
    let plan = plan_vitest(&root, &["--changed-file", "src/transport.ts"]);
    let selected = selected_files(&plan);

    for dropped in [
        "tests/unit/fully-mocked-via-setup.test.ts",
        "tests/unit/helper-mock-import.test.ts",
        "tests/unmocked/fully-mocked-direct.test.ts",
    ] {
        assert!(
            !selected.iter().any(|file| file == dropped),
            "expected mocked test `{dropped}` to be excluded, got {selected:?}"
        );
    }

    let alt = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["test_file"] == "tests/unit/alt-unmocked.test.ts")
        .expect("alternate unmocked test must stay selected");
    let has_direct_reason = alt["reasons"].as_array().unwrap().iter().any(|reason| {
        reason["path"].as_array().is_some_and(|path| {
            path.iter()
                .any(|node| node.as_str() == Some("src/direct-helper.ts"))
        })
    });
    assert!(
        has_direct_reason,
        "expected unmocked path through src/direct-helper.ts, got {alt:#}"
    );
}

#[test]
fn keeps_mocked_importers_when_mocked_file_is_deleted() {
    let temp = no_mistakes_core::test_support::materialize_saved_fixture(&fixture_dir());
    std::fs::remove_file(temp.path().join("src/client.ts")).unwrap();
    let diff = deleted_diff_path();
    let plan = plan_vitest(temp.path(), &["--diff", diff.to_str().unwrap()]);
    let selected = selected_files(&plan);
    assert!(
        selected
            .iter()
            .any(|file| file == "tests/unit/fully-mocked-via-setup.test.ts"),
        "deleting a mocked file must keep its consumers selected, got {selected:?}"
    );
}

#[test]
fn keeps_unmocked_queue_worker_path_when_selection_changes_adds_deleted_worker() {
    let temp = no_mistakes_core::test_support::materialize_saved_fixture(
        &deleted_queue_worker_fixture_dir(),
    );
    std::fs::remove_file(temp.path().join("src/deleted-worker.ts")).unwrap();
    let diff = temp.path().join("deleted-worker.diff");
    let plan = plan_vitest(temp.path(), &["--diff", diff.to_str().unwrap()]);
    assert_eq!(plan["fallback_triggered"], false, "plan: {plan:#}");
    let selected = selected_files(&plan);
    assert!(
        !selected
            .iter()
            .any(|file| file == "tests/queue-only-mocked.test.ts"),
        "expected mocked-only queue worker test to stay excluded, got {selected:?}"
    );
    let dual = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["test_file"] == "tests/queue-dual-path.test.ts")
        .unwrap_or_else(|| {
            panic!(
                "expected dual-path deleted queue worker test to remain selected, got {selected:?}"
            )
        });
    let has_unmocked_path = dual["reasons"].as_array().unwrap().iter().any(|reason| {
        reason["path"].as_array().is_some_and(|path| {
            path.iter()
                .any(|node| node.as_str() == Some("src/unmocked-wrapper.ts"))
                && path
                    .iter()
                    .any(|node| node.as_str() == Some("src/deleted-worker.ts"))
        })
    });
    assert!(
        has_unmocked_path,
        "expected unmocked path through src/unmocked-wrapper.ts to src/deleted-worker.ts, got {dual:#}"
    );
}
