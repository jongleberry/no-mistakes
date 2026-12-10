use super::super::{supplement_from_file, supplement_from_value, tests::fixture_root};
use super::migration_shape_projection;
use crate::test_support::FsSources;
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};

#[test]
fn migration_shape_restores_unproven_view_definitions_from_live_evidence() {
    let root = fixture_root();
    let migration = "view-enum-types.sql";
    let source = std::fs::read_to_string(root.join(migration)).unwrap();
    let facts = extract_migration_facts(&source);
    let state = SchemaState::from_named_files(&[(migration, &facts)]);
    let schema = Some("public");
    let catalog = "view-enum-types.json";
    let observed = std::fs::read_to_string(root.join(catalog)).unwrap();
    let live =
        supplement_from_value(&state, schema, serde_json::from_str(&observed).unwrap()).unwrap();
    let saved = supplement_from_file(&state, schema, &root, catalog, &FsSources).unwrap();
    let live = migration_shape_projection(&state, schema, Some(&live)).unwrap();
    let saved = migration_shape_projection(&state, schema, Some(&saved)).unwrap();

    assert!(saved
        .view_relation("grouped_widgets")
        .unwrap()
        .definition
        .is_empty());
    assert_eq!(
        live.try_view_query("grouped_widgets").unwrap().to_string(),
        "SELECT id AS widget_id FROM public.widgets GROUP BY id"
    );
    let proven = saved.view_relation("widget_states").unwrap();
    assert!(!proven.definition.is_empty());
    assert_eq!(
        live.view_relation("widget_states").unwrap().definition,
        proven.definition
    );
}
