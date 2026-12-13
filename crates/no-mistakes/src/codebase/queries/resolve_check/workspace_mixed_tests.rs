use super::tests::named_fixture;
use super::*;
use std::path::PathBuf;

#[test]
fn mixed_inline_type_operations_resolve_their_own_workspace_targets() {
    let report = compute(&ResolveCheckArgs {
        files: vec![PathBuf::from("packages/app/mixed.mts")],
        root: Some(named_fixture("workspace-resolve-check")),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();

    let rows = report
        .imports
        .iter()
        .map(|row| (row.kind, row.resolved.as_deref()))
        .collect::<Vec<_>>();
    assert_eq!(
        rows,
        vec![
            ("static", Some("packages/lib/mixed-runtime.mts")),
            ("type", Some("packages/lib/mixed-types.mts")),
            ("static", Some("packages/lib/mixed-runtime.mts")),
            ("type", Some("packages/lib/mixed-types.mts")),
        ]
    );
    assert!(report.all_resolve);
}
