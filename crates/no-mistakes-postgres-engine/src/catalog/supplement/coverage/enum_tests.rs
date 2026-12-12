use super::super::tests::fixture_root;
use super::super::{supplement_from_file, CatalogTreatment};
use crate::test_support::FsSources;
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;
use std::path::Path;

fn migration_state(root: &Path, migration: &str) -> SchemaState {
    let sql = std::fs::read_to_string(root.join(migration)).unwrap();
    let facts = extract_migration_facts(&sql);
    SchemaState::from_named_files(&[(migration, &facts)])
}

#[test]
fn quote_all_identifier_spellings_reconcile_enum_inventory_and_column_types() {
    let root = fixture_root();
    let state = migration_state(&root, "quote-all-enums.sql");

    for catalog in [
        "quote-all-enums-catalog-quoted.json",
        "quote-all-enums-catalog.json",
    ] {
        let result = supplement_from_file(&state, None, &root, catalog, &FsSources).unwrap();
        assert!(
            result.conflicts.is_empty(),
            "{catalog}: {:?}",
            result.conflicts
        );
        let projected = result.project(CatalogTreatment::Sql).unwrap();
        let table = projected.table("public.\"QuoteAllProbe\"").unwrap();
        let types = table
            .columns
            .iter()
            .map(|column| column.data_type.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            types,
            [
                "bigint",
                "public.row_state",
                "public.row_state[]",
                "public.\"bigint\""
            ],
            "{catalog}"
        );
        assert!(projected.enum_type("public.row_state").is_some());
        assert!(projected.enum_type("public.bigint").is_some());
    }
}

#[test]
fn modified_builtin_spellings_do_not_classify_as_same_named_enums() {
    let root = fixture_root();
    let state = migration_state(&root, "modified-builtin-enum.sql");

    for scope in [None, Some("public")] {
        let result = supplement_from_file(
            &state,
            scope,
            &root,
            "modified-builtin-enum-catalog.json",
            &FsSources,
        )
        .unwrap();
        assert!(
            result.conflicts.is_empty(),
            "{scope:?}: {:?}",
            result.conflicts
        );
        let projected = result.project(CatalogTreatment::Sql).unwrap();
        let table = projected.relation("public.measurements").unwrap();
        let enum_type = if scope.is_some() {
            "\"numeric(10,2)\""
        } else {
            "public.\"numeric(10,2)\""
        };
        assert_eq!(
            table
                .columns
                .iter()
                .map(|column| column.data_type.as_str())
                .collect::<Vec<_>>(),
            ["numeric(10,2)", enum_type],
            "{scope:?}"
        );
    }
}

#[test]
fn shadowed_enum_keys_do_not_classify_builtin_types_as_enum() {
    let root = fixture_root();
    let state = migration_state(&root, "shadowed-enum-mixed.sql");

    for scope in [None, Some("public")] {
        let unchanged = supplement_from_file(
            &state,
            scope,
            &root,
            "shadowed-enum-mixed-catalog.json",
            &FsSources,
        )
        .unwrap();
        assert!(
            unchanged.conflicts.is_empty(),
            "{scope:?}: {:?}",
            unchanged.conflicts
        );

        let drifted = supplement_from_file(
            &state,
            scope,
            &root,
            "shadowed-enum-mixed-drift.json",
            &FsSources,
        )
        .unwrap();
        assert!(
            drifted.conflicts.iter().any(|conflict| {
                conflict.object == "column:public.rooms.status" && conflict.field == "dataType"
            }),
            "{scope:?}: {:?}",
            drifted.conflicts
        );
        assert!(
            !drifted.conflicts.iter().any(|conflict| {
                conflict.object == "column:public.rooms.title" && conflict.field == "dataType"
            }),
            "{scope:?}: {:?}",
            drifted.conflicts
        );
    }
}

#[test]
fn enum_keys_reconcile_shadowed_and_unshadowed_inventory_across_replay_scopes() {
    let root = fixture_root();
    let state = migration_state(&root, "enum-key-matrix.sql");

    for replay_schema in [None, Some("public")] {
        let unchanged = supplement_from_file(
            &state,
            replay_schema,
            &root,
            "enum-key-matrix-catalog.json",
            &FsSources,
        )
        .unwrap();
        assert!(
            unchanged.conflicts.is_empty(),
            "{replay_schema:?}: {:?}",
            unchanged.conflicts
        );

        let values = supplement_from_file(
            &state,
            replay_schema,
            &root,
            "enum-key-matrix-values-drift.json",
            &FsSources,
        )
        .unwrap();
        for object in ["enum:public.text", "enum:public.row_state"] {
            assert!(
                values
                    .conflicts
                    .iter()
                    .any(|conflict| { conflict.object == object && conflict.field == "values" }),
                "{replay_schema:?} {object}: {:?}",
                values.conflicts
            );
        }

        let missing = supplement_from_file(
            &state,
            replay_schema,
            &root,
            "enum-key-matrix-missing.json",
            &FsSources,
        )
        .unwrap();
        for object in ["enum:public.bool", "enum:public.retired_state"] {
            assert!(
                missing
                    .conflicts
                    .iter()
                    .any(|conflict| { conflict.object == object && conflict.field == "presence" }),
                "{replay_schema:?} {object}: {:?}",
                missing.conflicts
            );
        }
    }
}
