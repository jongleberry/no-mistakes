use super::super::supplement_from_value;
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn single_source_view_qualifier_over_a_replayed_view_matches() {
    let sql = "CREATE TABLE jobs (id bigint);
        CREATE VIEW job_ids AS SELECT id FROM jobs;
        CREATE VIEW nested_job_ids AS SELECT id FROM job_ids;";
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
                "job_ids": {
                    "materialized": false,
                    "definition": " SELECT id FROM jobs"
                },
                "nested_job_ids": {
                    "materialized": false,
                    "definition": " SELECT job_ids.id FROM job_ids"
                }
            }
        }),
    )
    .unwrap();
    assert!(
        !result.conflicts.iter().any(|conflict| {
            conflict.object == "view:public.nested_job_ids" && conflict.field == "definition"
        }),
        "{:?}",
        result.conflicts
    );
}

#[test]
fn single_source_column_qualifier_spelling_matches() {
    let sql = "CREATE TABLE jobs (id bigint);
        CREATE VIEW job_ids AS SELECT jobs.id FROM jobs;";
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
                "job_ids": {
                    "materialized": false,
                    "definition": " SELECT id FROM jobs"
                }
            }
        }),
    )
    .unwrap();
    assert!(
        !result.conflicts.iter().any(|conflict| {
            conflict.object == "view:public.job_ids" && conflict.field == "definition"
        }),
        "{:?}",
        result.conflicts
    );
}

#[test]
fn outermost_cte_column_qualifier_matches() {
    let sql = "CREATE TABLE jobs (id bigint);
        CREATE VIEW picked_ids AS WITH x AS (SELECT id FROM jobs) SELECT id FROM x;";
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
                    "definition": "WITH x AS (SELECT jobs.id FROM jobs) SELECT id FROM x"
                }
            }
        }),
    )
    .unwrap();
    assert!(
        !result.conflicts.iter().any(|conflict| {
            conflict.object == "view:public.picked_ids" && conflict.field == "definition"
        }),
        "{:?}",
        result.conflicts
    );
}

#[test]
fn values_view_definition_matches_without_column_qualifier_normalization() {
    let sql = "CREATE VIEW one_row AS VALUES (1);";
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
                "one_row": {
                    "materialized": false,
                    "definition": " VALUES (1)"
                }
            }
        }),
    )
    .unwrap();
    assert!(
        !result.conflicts.iter().any(|conflict| {
            conflict.object == "view:public.one_row" && conflict.field == "definition"
        }),
        "{:?}",
        result.conflicts
    );
}
