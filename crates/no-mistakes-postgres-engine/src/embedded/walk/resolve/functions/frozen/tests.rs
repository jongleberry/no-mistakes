#[test]
fn only_closed_private_frozen_candidates_trigger_reference_walks() {
    let path = crate::test_support::rule_fixture_root("postgres-closed-identifiers")
        .with_file_name("frozen-followups")
        .join("tests/candidate-filtering.test.ts");
    let source = std::fs::read_to_string(&path).expect("saved fixture");
    no_mistakes_ts_facts::ast::with_program(&path, &source, |module, _| {
        let mut checked = Vec::new();
        let records = super::module_records_with(module, &source, |module, name| {
            checked.push(name.to_string());
            super::refs::references_allowed(module, name)
        });
        assert_eq!(checked, ["tables"]);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].0, "tables");
    })
    .expect("parse saved fixture");
}

#[test]
fn mutable_catalog_cannot_escape_to_has_own() {
    use crate::embedded::{extract_embedded_sql_from_source, EmbeddedSqlOptions};
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/issue-9767-guards/escaped.mts");
    let source = std::fs::read_to_string(&path).expect("saved fixture");
    no_mistakes_ts_facts::ast::with_program(&path, &source, |module, _| {
        assert!(super::refs::references_allowed(module, "catalog"));
        assert!(!super::refs::reads_only(module, "catalog"));
    })
    .expect("parse saved fixture");

    let options = EmbeddedSqlOptions::configured("db", &[]);
    let facts = extract_embedded_sql_from_source(&path, &source, &options);
    let call = facts.calls.iter().find(|call| call.line == 9).unwrap();
    assert!(call.sql_text.is_none());
    assert!(call.variants.is_empty());
}
