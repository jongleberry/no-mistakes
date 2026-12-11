use super::{fixture_dir, load_sql_files, SchemaState};

#[test]
fn view_output_proof_respects_system_relation_precedence() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-auxiliary-replay"),
        &["view-output-binding.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let system = state.relation("public", "system_oid").unwrap();
    let view = system.view.as_ref().unwrap();
    assert!(!system.coverage.columns.is_proven());
    assert!(!view.has_proven_definition());
    assert_eq!(
        view.unresolved_source_path().unwrap(),
        ["pg_temp", "pg_catalog", "public"]
    );
    for name in ["qualified_application_oid", "application_oid_first"] {
        let application = state.relation("public", name).unwrap();
        assert!(application.coverage.columns.is_proven(), "{name}");
        assert_eq!(application.columns[0].data_type, "uuid", "{name}");
    }
}

#[test]
fn a_conditional_earlier_view_blocks_unqualified_output_proof() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-auxiliary-replay"),
        &["view-output-conditional-binding.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let ambiguous = state.relation("public", "unqualified_event_ids").unwrap();
    assert!(!ambiguous.coverage.columns.is_proven());
    assert!(!ambiguous.view.as_ref().unwrap().has_proven_definition());
    let qualified = state.relation("public", "qualified_event_ids").unwrap();
    assert!(qualified.coverage.columns.is_proven());
    assert_eq!(qualified.columns[0].data_type, "uuid");
}
