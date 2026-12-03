use super::{fixture_dir, load_sql_files};
use no_mistakes_postgres_sql::schema_state::{SchemaState, SqlSchemaEventKind};

#[test]
fn extracts_column_types_constraint_details_and_sequence_ownership() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["coverage_extract_ddl.sql"]);
    let facts = &loaded[0].1;
    assert!(
        facts.ddl_facts().unanalyzable_statements.is_empty(),
        "{:#?}",
        facts.ddl_facts().unanalyzable_statements
    );

    let state = SchemaState::from_migration_files(&[facts]);
    assert!(
        state.opaque_statements.is_empty(),
        "{:#?}",
        state.opaque_statements
    );
    let child = state.relation("public", "extraction_child").unwrap();
    assert_eq!(child.columns[1].data_type, "bit varying");
    assert!(child.columns[1].nullable);
    assert_eq!(child.columns[2].data_type, "character varying");
    assert!(child.foreign_keys["extraction_child_parent_id_fkey"].deferrable);
    assert!(child
        .check_constraints
        .contains_key("extraction_child_parent_id_check"));
    assert_eq!(
        state.sequences[&("public".into(), "extraction_owned".into())].owned_by,
        Some((
            "public".into(),
            "extraction_child".into(),
            "parent_id".into()
        ))
    );
    assert_eq!(
        state.sequences[&("public".into(), "extraction_unowned".into())].owned_by,
        None
    );
}

#[test]
fn search_path_facts_distinguish_unresolved_mutations_from_unrelated_queries() {
    use SqlSchemaEventKind::{SearchPath, UnknownSearchPath};

    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["coverage_extract_search_path.sql"],
    );
    let facts = loaded[0].1.ddl_facts();
    assert!(
        facts.unanalyzable_statements.is_empty(),
        "{:#?}",
        facts.unanalyzable_statements
    );
    let events: Vec<_> = facts
        .schema_events
        .iter()
        .map(|event| (event.line, event.kind.clone()))
        .collect();
    assert_eq!(
        events,
        [
            (1, UnknownSearchPath { local: Some(false) }),
            (2, UnknownSearchPath { local: Some(true) }),
            (3, UnknownSearchPath { local: Some(false) }),
            (4, UnknownSearchPath { local: Some(false) }),
            (5, UnknownSearchPath { local: Some(false) }),
            (6, UnknownSearchPath { local: None }),
            (7, UnknownSearchPath { local: None }),
            (8, UnknownSearchPath { local: Some(false) }),
            (9, UnknownSearchPath { local: Some(false) }),
            (
                14,
                SearchPath {
                    schemas: vec!["public".into()],
                    default: false,
                    local: false,
                },
            ),
        ]
    );
}
