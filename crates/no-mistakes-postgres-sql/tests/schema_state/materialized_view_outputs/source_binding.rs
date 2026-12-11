use super::{fixture_dir, load_sql_files, SchemaState};

#[test]
fn projected_view_columns_retain_search_path_type_uncertainty() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-auxiliary-replay"),
        &["view-output-type-shadow.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    use no_mistakes_postgres_sql::schema_state::PossibleTypeSchemas;

    let jobs = state.relation("public", "jobs").unwrap();
    let status = jobs.columns[0].type_uncertainty.as_ref().unwrap();
    assert_eq!(
        status.possible_schemas.shadowed_enum().unwrap(),
        ["audit", "public"]
    );
    let external_id = jobs.columns[1].type_uncertainty.as_ref().unwrap();
    assert!(matches!(
        &external_id.possible_schemas,
        PossibleTypeSchemas::Unresolved(Some(path)) if path == &["audit", "public"]
    ));
    for name in ["job_statuses", "cached_job_statuses"] {
        let relation = state.relation("public", name).unwrap();
        assert!(relation.coverage.columns.is_proven(), "{name}");
        for (projected, authored) in relation.columns.iter().zip(&jobs.columns) {
            assert_eq!(projected.name, authored.name, "{name}");
            assert_eq!(projected.data_type, authored.data_type, "{name}");
            assert_eq!(projected.enum_type, None, "{name}");
            assert_eq!(
                projected.type_uncertainty, authored.type_uncertainty,
                "{name}"
            );
        }
        assert_eq!(relation.columns.len(), jobs.columns.len(), "{name}");
    }
}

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
