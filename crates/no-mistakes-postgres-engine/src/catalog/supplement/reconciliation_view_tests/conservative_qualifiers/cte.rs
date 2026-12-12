use super::super::super::supplement_from_value;
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn nested_query_inside_a_cte_keeps_its_qualifier() {
    let sql = "CREATE TABLE jobs (id bigint);
        CREATE TABLE job_codes (id bigint);
        CREATE VIEW picked_ids AS WITH x AS (SELECT (SELECT id FROM job_codes LIMIT 1) AS picked_id FROM jobs) SELECT picked_id FROM x;";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "views": {
                "picked_ids": {
                    "materialized": false,
                    "definition": "WITH x AS (SELECT (SELECT job_codes.id FROM job_codes LIMIT 1) AS picked_id FROM jobs) SELECT picked_id FROM x"
                }
            }
        }),
    )
    .unwrap();
    assert!(
        result.conflicts.iter().any(|conflict| {
            conflict.object == "view:public.picked_ids" && conflict.field == "definition"
        }),
        "{:?}",
        result.conflicts
    );
}

#[test]
fn cte_inside_a_subquery_keeps_its_qualifier() {
    let sql = "CREATE TABLE jobs (id bigint);
        CREATE TABLE job_codes (id bigint);
        CREATE VIEW picked_ids AS SELECT (WITH x AS (SELECT id FROM job_codes) SELECT id FROM x LIMIT 1) AS picked_id FROM jobs;";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "views": {
                "picked_ids": {
                    "materialized": false,
                    "definition": "SELECT (WITH x AS (SELECT job_codes.id FROM job_codes) SELECT id FROM x LIMIT 1) AS picked_id FROM jobs"
                }
            }
        }),
    )
    .unwrap();
    assert!(
        result.conflicts.iter().any(|conflict| {
            conflict.object == "view:public.picked_ids" && conflict.field == "definition"
        }),
        "{:?}",
        result.conflicts
    );
}
