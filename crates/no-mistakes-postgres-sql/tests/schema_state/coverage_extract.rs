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
    use SqlSchemaEventKind::{OpaqueTypeInventory, SearchPath, UnknownSearchPath};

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
            (3, OpaqueTypeInventory),
            (3, UnknownSearchPath { local: Some(false) }),
            (4, OpaqueTypeInventory),
            (4, UnknownSearchPath { local: Some(false) }),
            (5, OpaqueTypeInventory),
            (5, UnknownSearchPath { local: Some(false) }),
            (6, OpaqueTypeInventory),
            (6, UnknownSearchPath { local: None }),
            (7, OpaqueTypeInventory),
            (7, UnknownSearchPath { local: None }),
            (8, OpaqueTypeInventory),
            (8, UnknownSearchPath { local: Some(false) }),
            (9, OpaqueTypeInventory),
            (9, UnknownSearchPath { local: Some(false) }),
            (13, OpaqueTypeInventory),
            (14, OpaqueTypeInventory),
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

#[test]
fn compatibility_rewrites_preserve_malformed_ddl_diagnostics() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["coverage_extract_invalid_ddl.sql"],
    );
    let facts = &loaded[0].1;
    let ddl = facts.ddl_facts();
    let rejected: Vec<_> = ddl
        .unanalyzable_statements
        .iter()
        .map(|statement| statement.line)
        .collect();
    assert_eq!(
        rejected,
        [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]
    );

    let state = SchemaState::from_migration_files(&[facts]);
    let before = state.relation("public", "before_invalid").unwrap();
    assert_eq!(before.columns[0].identity, None);
    assert!(state.relation("public", "after_invalid").is_some());
    assert!(state.sequences.is_empty());
}

#[test]
fn cloned_definitions_are_opaque_and_quoted_type_names_keep_their_case() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["coverage_extract_clone.sql"]);
    let facts = &loaded[0].1;
    assert!(
        facts.ddl_facts().unanalyzable_statements.is_empty(),
        "{:#?}",
        facts.ddl_facts().unanalyzable_statements
    );

    let state = SchemaState::from_migration_files(&[facts]);
    let source = state.relation("public", "extraction_source").unwrap();
    assert_eq!(source.columns[0].data_type, r#""INT4""#);
    assert!(source.coverage.all_proven());

    let clone = state.relation("public", "extraction_clone").unwrap();
    assert!(!clone.coverage.columns.is_proven());
    assert!(!clone.coverage.constraints.is_proven());
    assert!(!clone.coverage.indexes.is_proven());
    assert!(clone.coverage.partitions.is_proven());
}

#[test]
fn an_alter_rename_spelling_from_another_dialect_cannot_prove_a_postgres_rename() {
    use no_mistakes_postgres_sql::SchemaCoverageCategory;

    let file = "coverage_extract_dialect_rename.sql";
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &[file]);
    let state = SchemaState::from_migration_files(&[&loaded[0].1]);
    assert!(state.relation("public", "rename_subject").is_some());
    assert!(state.relation("public", "unsupported_name").is_none());
    let control = state.relation("public", "renamed_control").unwrap();
    assert!(control.coverage.all_proven());
    assert_eq!(state.opaque_statements.len(), 1);
    let opaque = &state.opaque_statements[0];
    assert_eq!(
        opaque.target,
        Some(("public".into(), "rename_subject".into()))
    );
    assert_eq!(opaque.line, 4);
    assert_eq!(opaque.categories, SchemaCoverageCategory::ALL);
}
