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
        .args(["impacted-checks", "--root"])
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
