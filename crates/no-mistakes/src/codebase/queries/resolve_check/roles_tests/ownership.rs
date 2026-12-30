use super::{check_json, compute_many, roles_root, ResolveCheckArgs};

#[test]
fn resolve_check_reads_referenced_owner_and_base_but_skips_unrelated_package() {
    let root = roles_root("scope");
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let _guard = crate::diagnostics::InvocationGuard::install(observer.clone());
    let report = check_json(root.clone(), "packages/app/main.ts");
    let reads = observer.source_read_snapshot();
    for config in [
        "tsconfig.json",
        "config/tsconfig.app.json",
        "config/base.json",
    ] {
        assert_eq!(reads.get(&root.join(config)), Some(&1), "{reads:?}");
    }
    assert!(
        !reads.contains_key(&root.join("packages/other/tsconfig.json")),
        "{reads:?}"
    );
    assert_eq!(
        report["imports"][0]["compilerTarget"], "packages/app/data.json",
        "{report}"
    );
}

#[test]
fn resolve_check_keeps_distinct_owners_in_one_batch() {
    let root = roles_root("owner");
    let reports = compute_many(&ResolveCheckArgs {
        root: Some(root),
        files: vec!["nested/use.ts".into(), "nested/included.ts".into()],
        tsconfig: None,
        format: None,
        json: true,
    })
    .unwrap();
    let rows = serde_json::to_value(reports).unwrap();
    for report in rows.as_array().unwrap() {
        let included = report["file"] == "nested/included.ts";
        assert_eq!(
            report["imports"][0]["runtimeTarget"].is_string(),
            included,
            "{report}"
        );
        assert_eq!(
            report["imports"][1]["compilerTarget"].is_null(),
            included,
            "{report}"
        );
    }
    let single = check_json(roles_root("owner").join("nested"), "use.ts");
    assert_eq!(
        single["imports"][0]["runtimeTarget"], "model.ts",
        "{single}"
    );
}
