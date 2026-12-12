use super::{supplement_from_value, CatalogTreatment};
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn same_named_row_type_overloads_keep_separate_snapshot_entries() {
    let sql = "CREATE TABLE public.payload (id bigint);
        CREATE SCHEMA audit;
        CREATE TABLE audit.payload (id bigint);
        SET search_path TO public, pg_catalog;
        CREATE FUNCTION public.rank(p payload) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
        SET search_path TO audit, public;
        CREATE FUNCTION public.rank(p payload) RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "payload": {
                    "columns": { "id": { "dataType": "bigint", "nullable": true, "ordinalPosition": 1 } },
                    "indexes": {}
                }
            },
            "functions": {
                "rank(payload)": {
                    "definition": "CREATE OR REPLACE FUNCTION public.rank(p payload)
 RETURNS integer
 LANGUAGE sql
AS $function$ SELECT 1 $function$",
                    "returnsSet": false
                },
                "rank(audit.payload)": {
                    "definition": "CREATE OR REPLACE FUNCTION public.rank(p audit.payload)
 RETURNS integer
 LANGUAGE sql
AS $function$ SELECT 2 $function$",
                    "returnsSet": false
                }
            }
        }),
    )
    .unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    assert_eq!(
        result
            .project(CatalogTreatment::Sql)
            .unwrap()
            .functions()
            .count(),
        2
    );
}

#[test]
fn covers_routine_matches_catalog_keys_spelled_with_argument_names() {
    // The migration replay carries no stock_limit definition, so only the
    // catalog spelling can satisfy the lookup.
    let sql = "CREATE TABLE public.accounts (id bigint);";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let catalog = |key: &str, definition: &str| {
        supplement_from_value(
            &state,
            Some("public"),
            serde_json::json!({
                "formatVersion": 2,
                "coverage": "complete",
                "schema": "public",
                "tables": {},
                "functions": {
                    key: { "definition": definition, "returnsSet": false }
                }
            }),
        )
        .unwrap()
    };
    let key = no_mistakes_postgres_sql::SchemaFunctionKey {
        schema: "public".into(),
        name: "stock_limit".into(),
        argument_types: vec!["integer".into()],
    };
    // The catalog generator spells identity arguments with declared names.
    let named = catalog(
        "stock_limit(max_items integer)",
        "CREATE OR REPLACE FUNCTION public.stock_limit(max_items integer) RETURNS integer LANGUAGE sql RETURN 20",
    );
    assert!(named.covers_routine(&key));
    // A different overload of the same name never covers the exact target.
    let overload = catalog(
        "stock_limit(max_items text)",
        "CREATE OR REPLACE FUNCTION public.stock_limit(max_items text) RETURNS integer LANGUAGE sql RETURN 20",
    );
    assert!(!overload.covers_routine(&key));
    // PostgreSQL stores the serial pseudo-type as integer, so a catalogued
    // `serial` argument is always a user-defined type and never covers the
    // integer target.
    let serial = catalog(
        "stock_limit(max_items serial)",
        "CREATE OR REPLACE FUNCTION public.stock_limit(max_items serial) RETURNS integer LANGUAGE sql RETURN 20",
    );
    assert!(!serial.covers_routine(&key));
}
