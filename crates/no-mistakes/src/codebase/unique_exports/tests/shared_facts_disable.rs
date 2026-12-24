use super::*;

#[test]
fn source_files_from_facts_preserves_disabled_parse_errors() {
    let root = fixture("unique-exports-edge-cases");
    let file = root.join("src/disabled-invalid.ts");
    let files = vec![file];
    let facts = crate::codebase::check_facts::collect_check_facts(
        &root,
        files.clone(),
        crate::codebase::check_facts::CheckFactPlan {
            symbols: true,
            source: true,
            ..Default::default()
        },
    );

    let error =
        match scan::test_support::collect_source_files_from_facts(&root, &files, &facts, false) {
            Err(error) => error,
            Ok(_) => panic!("suppression cannot make an unparseable source complete"),
        };
    assert!(error.to_string().contains("disabled-invalid.ts"));
}

#[test]
fn commonjs_exports_cannot_be_judged_without_member_reads() {
    let root = fixture("unique-exports-commonjs").join("reported");
    let files = crate::codebase::ts_source::discover_files(&root, &[]);
    let analyze = |member_reads| {
        let plan = crate::codebase::check_facts::CheckFactPlan {
            symbols: true,
            member_reads,
            source: true,
            ..Default::default()
        };
        let facts = crate::codebase::check_facts::collect_check_facts(&root, files.clone(), plan);
        analyze_project_with_facts(&root, None, None, &facts)
    };

    assert!(!analyze(true).unwrap().is_empty());
    let error = analyze(false).unwrap_err();
    assert!(
        error.to_string().contains("missing member reads"),
        "{error}"
    );
}
