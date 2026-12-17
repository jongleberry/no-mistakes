use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_rules::redundant_index::{catalog, Options};

fn load_catalog(json: &str) -> SchemaCatalog {
    SchemaCatalog::from_json(json).expect("load the saved schema catalog")
}

#[test]
fn complete_catalog_marks_no_unmatched_quoted_allow_entry_used() {
    let schema = load_catalog(include_str!(
        "../../../test-cases/rules/postgres-redundant-index/fixture/quoted-allow-list-identity/schema.json"
    ));
    let diagnostics = catalog::scan(&schema, false).expect("scan the complete catalog");
    let options = Options::new("", [r#"users."idx.note""#.into()], false);
    let findings = catalog::findings("schema.json", &diagnostics, &options);
    assert!(findings.is_empty(), "{findings:#?}");
    assert!(!options.usage.is_used(0));
}

#[test]
fn catalog_scan_requires_complete_coverage() {
    let schema = load_catalog(include_str!(
        "../../../test-cases/rules/postgres-redundant-index/fixture/catalog-ordering-only/schema.json"
    ));
    let error = catalog::scan(&schema, false)
        .err()
        .expect("reject ordering-only catalog");
    assert!(error.to_string().contains("requires a complete catalog"));
}

#[test]
fn complete_catalog_findings_leave_unmatched_allowed_indexes_unused() {
    let options = Options::new("", ["events.idx_stale".into()], false);
    let findings = catalog::findings("schema.json", &[], &options);
    assert!(findings.is_empty(), "{findings:#?}");
    assert!(!options.usage.is_used(0));
}
