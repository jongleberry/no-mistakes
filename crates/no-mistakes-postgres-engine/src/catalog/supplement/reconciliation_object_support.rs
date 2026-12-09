use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

pub(super) fn object_replay_state() -> SchemaState {
    let sql = "CREATE TYPE job_state AS ENUM ('queued', 'done');
        CREATE FUNCTION rank_job_state(state PUBLIC.job_state) RETURNS integer LANGUAGE sql IMMUTABLE AS $$ SELECT 1 $$;
        CREATE TABLE job_rows (id bigint NOT NULL, state job_state);
        CREATE VIEW job_row_ids AS SELECT id FROM PUBLIC.job_rows;
        CREATE MATERIALIZED VIEW job_row_summary AS SELECT id FROM job_rows;
        CREATE UNIQUE INDEX job_row_summary_id_idx ON job_row_summary(id);";
    let facts = extract_migration_facts(sql);
    SchemaState::from_named_files(&[("objects.sql", &facts)])
}

pub(super) fn object_catalog_extra(
    functions: serde_json::Value,
    enums: serde_json::Value,
    views: serde_json::Value,
) -> serde_json::Value {
    serde_json::json!({
        "formatVersion": 2,
        "coverage": "complete",
        "schema": "public",
        "tables": {
            "job_rows": {
                "columns": {
                    "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 },
                    "state": { "dataType": "job_state", "nullable": true, "ordinalPosition": 2 }
                },
                "rowSecurity": { "enabled": false, "forced": false, "policies": {} },
                "indexes": {}
            }
        },
        "functions": functions,
        "enums": enums,
        "views": views
    })
}
