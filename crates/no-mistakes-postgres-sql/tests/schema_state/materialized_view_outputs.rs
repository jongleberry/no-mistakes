use super::{load_sql_files, SchemaState};
use std::path::Path;

#[test]
fn materialized_view_definitions_preserve_output_names_and_types() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-materialized-view-shape/fixture/migration-replay/migrations",
    );
    let loaded = load_sql_files(&fixture, &["00_guard.sql", "01_views.sql"]);
    for migrations in [&loaded[1..], loaded.as_slice()] {
        let files: Vec<_> = migrations
            .iter()
            .map(|(name, facts)| (name.as_str(), facts))
            .collect();
        let state = SchemaState::from_named_files(&files);
        for (view, name, data_type) in [
            ("rebuilt", "id", "integer"),
            ("cte_widgets", "id", "integer"),
            ("over_view", "id", "integer"),
            ("cast_widgets", "id", "bigint"),
            ("filtered", "total", "bigint"),
            ("combined", "total", "integer"),
            ("explicit_count", "total", "bigint"),
        ] {
            let relation = state.relation("public", view).unwrap();
            assert!(
                relation.view.as_ref().unwrap().has_proven_definition(),
                "{view}"
            );
            assert!(relation.coverage.columns.is_proven(), "{view}");
            let [column] = relation.columns.as_slice() else {
                panic!("{view} should have one output column");
            };
            assert_eq!(
                (column.name.as_str(), column.data_type.as_str()),
                (name, data_type),
                "{view}"
            );
        }
        for view in ["unresolved_function", "uncertain_count"] {
            let relation = state.relation("public", view).unwrap();
            assert!(
                !relation.view.as_ref().unwrap().has_proven_definition(),
                "{view}"
            );
            assert!(!relation.coverage.columns.is_proven(), "{view}");
        }
    }
}
