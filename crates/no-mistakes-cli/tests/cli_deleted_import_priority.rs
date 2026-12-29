use std::fs::File;
use std::path::Path;
use std::process::Command;

#[test]
fn impacted_checks_deleted_imports_follow_resolution_priority() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/impacted-checks/deleted-resolution-priority");
    let quote = ("verify-quotes", "src/quotes.ts");
    let catalog = ("verify-catalog", "src/catalog-override.ts");
    let cases: [(&str, &[(&str, &str)]); 4] = [
        ("preferred-deleted.diff", &[quote]),
        ("fallback-deleted.diff", &[]),
        ("alias-deleted.diff", &[catalog]),
        ("combined-deletions.diff", &[catalog, quote]),
    ];
    for (diff, expected) in cases {
        assert_deletion_selection(&root, diff, expected);
    }
}

#[test]
fn impacted_checks_deleted_imports_skip_an_unused_loader() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/impacted-checks/deleted-import-reachability");
    assert_deletion_selection(
        &root,
        "unused-loader.diff",
        &[("verify-seasonal", "src/seasonal.js")],
    );
}

#[test]
fn impacted_checks_deleted_imports_include_reachable_vitest_loads() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/impacted-checks/deleted-vitest-import");
    assert_deletion_selection(
        &root,
        "deleted-forecast.diff",
        &[
            ("verify-actual", "src/forecast.ts"),
            ("verify-mock", "src/forecast.ts"),
        ],
    );
}

#[test]
fn impacted_checks_deleted_workspace_subpaths_follow_resolution_priority() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/impacted-checks/deleted-workspace-subpath");
    assert_deletion_selection(
        &root,
        "deleted-preferred.diff",
        &[("verify-forecast", "packages/catalog/forecast/index.ts")],
    );
    assert_deletion_selection(&root, "deleted-unused.diff", &[]);
}

fn assert_deletion_selection(root: &Path, diff: &str, expected: &[(&str, &str)]) {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0", "impacted-checks", "--root"])
        .arg(root)
        .args(["--generic-only", "--diff-stdin", "--format", "json"])
        .stdin(File::open(root.join(diff)).unwrap())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{diff}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["fallback_triggered"], false, "{diff}: {report}");
    let actual: Vec<_> = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|check| {
            let files = check["files"].as_array().unwrap();
            assert_eq!(files.len(), 1, "{diff}: {check}");
            (check["name"].as_str().unwrap(), files[0].as_str().unwrap())
        })
        .collect();
    assert_eq!(actual, expected, "{diff}: {report}");
}

#[test]
fn deleted_workspace_export_selects_only_importers_using_its_condition() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/impacted-checks/deleted-conditions");
    assert_deletion_selection(&root, "deleted-bun.diff", &[("test-bun", "kit/bun.ts")]);
    for framework in [Some("bun"), Some("vitest"), None] {
        assert_deleted_plan(&root, framework, "bun-app/main.test.ts");
    }
}

#[test]
fn deleted_workspace_subpath_selects_a_direct_test_importer() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/impacted-checks/deleted-conditions-direct");
    assert_deleted_plan(&root, Some("bun"), "value.test.ts");
}

#[test]
fn deleted_module_selects_tests_imported_through_other_tests() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/impacted-checks/deleted-test-chain-relative");
    assert_deleted_plan_files(
        &root,
        Some("vitest"),
        "deleted-value.diff",
        &["cycle.test.ts", "first.test.ts", "second.test.ts"],
    );
}

#[test]
fn deleted_workspace_export_selects_tests_imported_through_other_tests() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/impacted-checks/deleted-conditions-chain");
    assert_deleted_plan_files(
        &root,
        Some("vitest"),
        "deleted-bun.diff",
        &[
            "bun-app/chain-cycle.test.ts",
            "bun-app/chain-first.test.ts",
            "bun-app/chain-second.test.ts",
            "bun-app/main.test.ts",
        ],
    );
}

fn assert_deleted_plan(root: &Path, framework: Option<&str>, expected: &str) {
    assert_deleted_plan_files(root, framework, "deleted-bun.diff", &[expected]);
}

fn assert_deleted_plan_files(root: &Path, framework: Option<&str>, diff: &str, expected: &[&str]) {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "--lock-timeout",
            "0",
            "tests",
            "plan",
            "--full-suite-threshold=off",
        ])
        .args(framework)
        .args(["--environment", "limited"])
        .arg("--root")
        .arg(root)
        .args(["--diff-stdin", "--format", "json"])
        .stdin(File::open(root.join(diff)).unwrap())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["fallback_triggered"], false, "{report}");
    let mut actual: Vec<_> = report["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    actual.sort_unstable();
    assert_eq!(actual, expected, "{report}");
    if diff == "deleted-bun.diff" {
        assert!(
            report["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .any(|test| {
                    test["reasons"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|reason| reason["changed_file"] == "kit/bun.ts")
                }),
            "{report}"
        );
    }
}

#[test]
fn manually_named_deleted_module_reaches_barrel_readers() {
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/manual-deletion");
    let fixture = crate::git_tracked_rule::materialize_tracked(&source);
    let root = fixture.path();
    std::fs::rename(root.join("tide.ts"), root.join("wave.ts")).unwrap();

    for runner in ["vitest", "jest"] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["--lock-timeout", "0", "tests", "plan", runner, "--root"])
            .arg(root)
            .args([
                "--changed-file",
                "tide.ts",
                "--changed-file",
                "wave.ts",
                "--format",
                "json",
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let tests = plan["selected_tests"].as_array().unwrap();
        assert_eq!(tests.len(), 1, "{runner}: {plan}");
        assert_eq!(tests[0]["test_file"], "coast.test.ts");
        assert_eq!(tests[0]["reasons"][0]["changed_file"], "tide.ts");
        assert_eq!(plan["fallback_triggered"], false);
        assert_eq!(plan["warnings"], serde_json::json!([]));
    }
}
