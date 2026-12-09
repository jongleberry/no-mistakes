use super::reconciliation_object_support::{object_catalog_extra, object_replay_state};
use super::CatalogTreatment;
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn replayed_object_drift_conflicts_by_identity() {
    let state = object_replay_state();
    let result = super::supplement_from_value(
        &state,
        Some("public"),
        object_catalog_extra(
            serde_json::json!({
                "rank_job_state(job_state)": {
                    "definition": "CREATE OR REPLACE FUNCTION public.rank_job_state(state job_state)\n RETURNS integer\n LANGUAGE sql\n IMMUTABLE\nAS $function$ SELECT 2 $function$",
                    "returnsSet": true
                }
            }),
            serde_json::json!({ "job_state": { "values": ["queued", "canceled"] } }),
            serde_json::json!({
                "job_row_ids": { "materialized": false, "definition": "SELECT state FROM job_rows" },
                "job_row_summary": { "materialized": false, "definition": "SELECT id FROM job_rows" }
            }),
        ),
    )
    .unwrap();
    let fields: Vec<_> = result
        .conflicts
        .iter()
        .map(|conflict| (conflict.object.as_str(), conflict.field))
        .collect();
    assert_eq!(
        fields,
        [
            ("view:public.job_row_ids", "definition"),
            ("view:public.job_row_summary", "relationKind"),
            (
                "function:public.rank_job_state(public.job_state)",
                "definition"
            ),
            (
                "function:public.rank_job_state(public.job_state)",
                "returnsSet"
            ),
            ("enum:public.job_state", "values"),
        ]
    );
}

#[test]
fn observed_table_replacing_replayed_view_conflicts_and_projects_database_table() {
    let state = object_replay_state();
    let mut catalog = object_catalog_extra(
        serde_json::json!({}),
        serde_json::json!({}),
        serde_json::json!({}),
    );
    catalog["tables"]["job_row_ids"] = serde_json::json!({
        "columns": { "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 } },
        "indexes": {}
    });
    let result = super::supplement_from_value(&state, Some("public"), catalog).unwrap();
    assert!(result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.job_row_ids"
            && conflict.field == "relationKind"
            && conflict.catalog_value == "table"
    }));
    let database = result.project(CatalogTreatment::Database).unwrap();
    assert!(database.view_relation("job_row_ids").is_none());
    assert!(database.table("job_row_ids").is_some());
}

#[test]
fn scoped_observation_reconciles_objects_in_a_multischema_projection() {
    let migration = "CREATE TYPE public.shared_state AS ENUM ('queued', 'done');
        CREATE TYPE audit.event_state AS ENUM ('queued');
        CREATE FUNCTION public.use_shared_state(state shared_state) RETURNS integer LANGUAGE sql IMMUTABLE AS $$ SELECT 1 $$;
        CREATE TABLE public.entries (state shared_state);
        CREATE TABLE audit.entries (id bigint, state audit.event_state);";
    let facts = extract_migration_facts(migration);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let result = super::supplement_from_value(
        &state,
        None,
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "entries": {
                    "columns": { "state": { "dataType": "shared_state", "nullable": true, "ordinalPosition": 1 } },
                    "rowSecurity": { "enabled": false, "forced": false, "policies": {} },
                    "indexes": {}
                }
            },
            "functions": {
                "use_shared_state(shared_state)": {
                    "definition": "CREATE OR REPLACE FUNCTION public.use_shared_state(state shared_state)\n RETURNS integer\n LANGUAGE sql\n IMMUTABLE\nAS $function$ SELECT 1 $function$",
                    "returnsSet": false
                }
            },
            "enums": { "shared_state": { "values": ["queued", "done"] } },
            "views": {}
        }),
    )
    .unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    assert_eq!(catalog.functions().count(), 1);
    assert_eq!(catalog.enums().count(), 2);
}

#[test]
fn observed_function_keys_with_argument_names_match_by_identity() {
    let state = object_replay_state();
    let result = super::supplement_from_value(
        &state,
        Some("public"),
        object_catalog_extra(
            serde_json::json!({
                "rank_job_state(state job_state)": {
                    "definition": "CREATE OR REPLACE FUNCTION public.rank_job_state(state job_state)\n RETURNS integer\n LANGUAGE sql\n IMMUTABLE\nAS $function$ SELECT 1 $function$",
                    "returnsSet": false
                }
            }),
            serde_json::json!({}),
            serde_json::json!({}),
        ),
    )
    .unwrap();
    assert!(
        !result
            .conflicts
            .iter()
            .any(|conflict| conflict.object.starts_with("function:")),
        "{:?}",
        result.conflicts
    );
}
