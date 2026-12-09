use super::{supplement_from_value, CatalogTreatment};
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn signature_types_stay_bound_to_the_creation_search_path() {
    let sql = "CREATE TYPE public.job_state AS ENUM ('queued');
        CREATE SCHEMA audit;
        CREATE TYPE audit.job_state AS ENUM ('queued');
        SET search_path TO public, pg_catalog;
        CREATE FUNCTION public.current_state() RETURNS job_state LANGUAGE sql AS $$ SELECT 'queued'::job_state $$;
        SET search_path TO audit, public;";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let unchanged = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "enums": { "job_state": { "values": ["queued"] } },
            "functions": {
                "current_state()": {
                    "definition": "CREATE OR REPLACE FUNCTION public.current_state()
 RETURNS job_state
 LANGUAGE sql
AS $function$ SELECT 'queued'::job_state $function$",
                    "returnsSet": false
                }
            }
        }),
    )
    .unwrap();
    assert!(unchanged.conflicts.is_empty(), "{:?}", unchanged.conflicts);

    let replaced = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "enums": { "job_state": { "values": ["queued"] } },
            "functions": {
                "current_state()": {
                    "definition": "CREATE OR REPLACE FUNCTION public.current_state()
 RETURNS audit.job_state
 LANGUAGE sql
AS $function$ SELECT 'queued'::job_state $function$",
                    "returnsSet": false
                }
            }
        }),
    )
    .unwrap();
    assert!(replaced.conflicts.iter().any(|conflict| {
        conflict.object == "function:public.current_state()" && conflict.field == "definition"
    }));
    let catalog = replaced.project(CatalogTreatment::Database).unwrap();
    assert_eq!(catalog.functions().count(), 1);
}

#[test]
fn table_return_column_types_follow_the_same_recorded_positions() {
    let sql = "CREATE TYPE row_state AS ENUM ('queued');
        CREATE FUNCTION state_rows() RETURNS TABLE(state row_state, rows bigint) LANGUAGE sql AS $$ SELECT 'queued'::row_state, 1::bigint $$;";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "enums": { "row_state": { "values": ["queued"] } },
            "functions": {
                "state_rows()": {
                    "definition": "CREATE OR REPLACE FUNCTION public.state_rows()
 RETURNS TABLE(state row_state, rows bigint)
 LANGUAGE sql
AS $function$ SELECT 'queued'::row_state, 1::bigint $function$",
                    "returnsSet": true
                }
            }
        }),
    )
    .unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
}
