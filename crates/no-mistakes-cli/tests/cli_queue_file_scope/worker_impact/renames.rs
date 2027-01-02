use super::{diff_plan, fixture, planned_tests, removed_side_warnings, run, Command};

#[test]
fn unreadable_rename_selects_old_jobs() {
    for diff in [
        "binary-rename.diff",
        "binary-patch.diff",
        "rename-unparseable.diff",
    ] {
        let report = diff_plan(&fixture(), diff);
        assert_eq!(removed_side_warnings(&report), ["src/rename-worker.ts"]);
        assert!(
            planned_tests(&report).contains(&"src/legacy.test.ts"),
            "{diff}: {report}"
        );
    }
}

#[test]
fn partial_registration_keeps_recovered_and_live_queues() {
    let report = diff_plan(&fixture(), "rename-partial.diff");
    assert_eq!(removed_side_warnings(&report), ["src/rename-worker.ts"]);
    let tests = planned_tests(&report);
    assert!(tests.contains(&"src/dual-own.test.ts"), "{report}");
    assert!(tests.contains(&"src/legacy.test.ts"), "{report}");
}

#[test]
fn readable_rename_keeps_exact_dispatch() {
    let report = diff_plan(&fixture(), "rename-readable.diff");
    assert!(removed_side_warnings(&report).is_empty(), "{report}");
    assert_eq!(
        planned_tests(&report),
        ["src/legacy.test.ts", "src/renamed.test.ts"]
    );
}

#[test]
fn fragment_keeps_processor_at_both_import_paths() {
    let copy = crate::saved_fixture::materialize_path(&fixture());
    let root = copy.path();
    for old_import in [false, true] {
        if old_import {
            std::fs::copy(
                root.join("old-consumer.txt"),
                root.join("src/dual-consumer-worker.ts"),
            )
            .unwrap();
        }
        let report = diff_plan(root, "rename-dual.diff");
        assert_eq!(removed_side_warnings(&report), ["src/old-dual.ts"]);
        let tests = planned_tests(&report);
        assert!(
            report["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .any(|test| {
                    test["test_file"] == "src/dual-shared-legacy.test.ts"
                        && test["reasons"].as_array().unwrap().iter().any(|reason| {
                            reason["changed_file"] == "src/old-dual.ts"
                                && reason["via"][0] == "queue"
                        })
                }),
            "{old_import}: {report}"
        );
        assert!(
            tests.contains(&"src/dual-own.test.ts"),
            "{old_import}: {report}"
        );
    }
}

#[test]
fn split_widens_both_destinations_and_warns_once() {
    let report = diff_plan(&fixture(), "rename-split.diff");
    assert_eq!(removed_side_warnings(&report), ["src/old-dual.ts"]);
    let tests = planned_tests(&report);
    assert!(tests.contains(&"src/dual-own.test.ts"), "{report}");
    assert!(tests.contains(&"src/legacy.test.ts"), "{report}");
}

#[test]
fn impacted_checks_keeps_old_jobs() {
    let root = fixture();
    let report = run(
        &root,
        &[
            "impacted-checks",
            "--diff",
            root.join("binary-rename.diff").to_str().unwrap(),
        ],
    );
    assert!(
        report["checks"].as_array().unwrap().iter().any(|check| {
            check["kind"] == "test"
                && check["files"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|file| file == "src/legacy.test.ts")
        }),
        "{report}"
    );
}

#[test]
fn base_keeps_binary_rename_jobs() {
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
    std::fs::copy(
        root.join("binary-attributes.txt"),
        root.join(".gitattributes"),
    )
    .unwrap();
    std::fs::copy(
        root.join("old-worker.txt"),
        root.join("src/rename-worker.ts"),
    )
    .unwrap();
    git(&["add", "-A", "--", ".", ":!src/renamed-worker.ts"]);
    git(&["commit", "-q", "-m", "initial"]);
    git(&["rm", "src/rename-worker.ts"]);
    git(&["add", "src/renamed-worker.ts"]);
    git(&["commit", "-q", "-m", "rename worker"]);
    let report = run(
        root,
        &[
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--base",
            "HEAD~1",
        ],
    );
    assert_eq!(
        removed_side_warnings(&report),
        ["src/rename-worker.ts"],
        "{report}"
    );
    assert!(
        planned_tests(&report).contains(&"src/legacy.test.ts"),
        "{report}"
    );
}
