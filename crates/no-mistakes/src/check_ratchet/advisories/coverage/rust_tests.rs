use super::declarations;
use std::path::Path;

#[test]
fn rust_sites_report_cfg_gated_same_named_functions_incomplete() {
    let root = crate::test_support::rule_fixture_root("coverage-patch")
        .join("advisory-declarations/rust-cfg-same-name/swap")
        .canonicalize()
        .unwrap();
    let path = root.join("src/service.rs");
    let source = std::fs::read_to_string(&path).unwrap();
    let report = no_mistakes_metrics::collect_rust_complexity_report(&source, "src/service.rs")
        .expect("valid Rust fixture must parse");
    let decls = declarations::from_rust_report(&report);
    assert_eq!(
        declarations::select_enclosing(&decls.spans, 12),
        Some("platform_path")
    );
    assert!(decls.is_ambiguous_name("platform_path"));

    let sources = crate::codebase::rules::source_store_for_files(&[path]);
    let finding = crate::codebase::rules::RuleFinding {
        rule: crate::codebase::rules::COVERAGE_PATCH.into(),
        file: "src/service.rs".into(),
        line: 12,
        message: "uncovered changed line".into(),
        import: None,
        target: Some("uncovered-lines".into()),
        causes: Vec::new(),
        uncovered_lines: vec![12],
    };

    let (sites, failures) = super::sites(&root, &sources, &Default::default(), &[finding]);

    assert!(sites.is_empty());
    assert_eq!(failures.len(), 1);
    assert_eq!(
        failures[0].message,
        "cannot distinguish same-named Rust declaration scopes"
    );
    assert_eq!(
        failures[0].file.as_deref(),
        Some(Path::new("src/service.rs"))
    );
}
