use super::custom_conditions_tests::{assert_rows_in, fixture_root};
use super::{compute_many, ResolveCheckArgs};
use crate::codebase::ts_resolver::normalize_path;
use std::path::PathBuf;

#[test]
fn module_suffixes_match_in_standalone_and_prepared_reports() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tsconfig/module-suffixes"),
    );
    assert_rows_in(
        root.clone(),
        (
            "view.test.ts",
            None,
            true,
            &[
                ("./Button", "static", "resolved", Some("Button.ios.tsx")),
                ("./card", "static", "resolved", Some("card/index.native.ts")),
            ],
        ),
    );
    assert_rows_in(
        root,
        (
            "view.test.ts",
            Some("android.json"),
            false,
            &[
                ("./Button", "static", "resolved", Some("Button.android.tsx")),
                ("./card", "static", "unresolved", None),
            ],
        ),
    );
}

#[test]
fn resolve_check_batch_keeps_distinct_custom_conditions_isolated() {
    let root = fixture_root();
    let reports = compute_many(&ResolveCheckArgs {
        files: vec![
            PathBuf::from("inherited/entry.ts"),
            PathBuf::from("replaced/entry.ts"),
            PathBuf::from("cleared-null/entry.ts"),
            PathBuf::from("mode-node10/entry.ts"),
        ],
        root: Some(root),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    let by_file = |name: &str| reports.iter().find(|report| report.file == name).unwrap();
    assert!(by_file("inherited/entry.ts").all_resolve);
    assert_eq!(
        by_file("replaced/entry.ts").imports[0].resolved.as_deref(),
        Some("beta.ts")
    );
    assert_eq!(
        by_file("cleared-null/entry.ts").imports[0]
            .resolved
            .as_deref(),
        Some("fallback.ts")
    );
    assert_eq!(
        by_file("mode-node10/entry.ts").imports[0]
            .resolved
            .as_deref(),
        None
    );
}
