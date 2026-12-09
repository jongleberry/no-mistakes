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
