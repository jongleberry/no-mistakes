use super::supplement_from_value;
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn order_by_output_alias_shadowing_still_conflicts() {
    let sql = "CREATE TABLE jobs (id bigint, priority bigint);
        CREATE VIEW prioritized_jobs AS SELECT jobs.priority AS id, jobs.id AS job_id FROM jobs ORDER BY id LIMIT 1;";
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
                "jobs": {
                    "columns": {
                        "id": { "dataType": "bigint", "nullable": true, "ordinalPosition": 1 },
                        "priority": { "dataType": "bigint", "nullable": true, "ordinalPosition": 2 }
                    },
                    "indexes": {}
                }
            },
            "views": {
                "prioritized_jobs": {
                    "materialized": false,
                    "definition": " SELECT jobs.priority AS id, jobs.id AS job_id FROM jobs ORDER BY jobs.id LIMIT 1"
                }
            }
        }),
    )
    .unwrap();
    assert!(
        result.conflicts.iter().any(|conflict| {
            conflict.object == "view:public.prioritized_jobs" && conflict.field == "definition"
        }),
        "{:?}",
        result.conflicts
    );
}

#[test]
fn order_by_matching_input_column_spelling_still_matches() {
    let sql = "CREATE TABLE jobs (id bigint);
        CREATE VIEW ordered_jobs AS SELECT jobs.id FROM jobs ORDER BY jobs.id LIMIT 1;";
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
                "jobs": {
                    "columns": { "id": { "dataType": "bigint", "nullable": true, "ordinalPosition": 1 } },
                    "indexes": {}
                }
            },
            "views": {
                "ordered_jobs": {
                    "materialized": false,
                    "definition": " SELECT id FROM jobs ORDER BY id LIMIT 1"
                }
            }
        }),
    )
    .unwrap();
    assert!(
        !result.conflicts.iter().any(|conflict| {
            conflict.object == "view:public.ordered_jobs" && conflict.field == "definition"
        }),
        "{:?}",
        result.conflicts
    );
}

#[test]
fn order_by_function_output_shadowing_still_conflicts() {
    let sql = "CREATE TABLE jobs (name text, lower text);
        CREATE VIEW lowered_jobs AS SELECT pg_catalog.lower(jobs.name) FROM jobs ORDER BY lower LIMIT 1;";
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
                "jobs": {
                    "columns": {
                        "name": { "dataType": "text", "nullable": true, "ordinalPosition": 1 },
                        "lower": { "dataType": "text", "nullable": true, "ordinalPosition": 2 }
                    },
                    "indexes": {}
                }
            },
            "views": {
                "lowered_jobs": {
                    "materialized": false,
                    "definition": " SELECT pg_catalog.lower(jobs.name) FROM jobs ORDER BY jobs.lower LIMIT 1"
                }
            }
        }),
    )
    .unwrap();
    assert!(
        result.conflicts.iter().any(|conflict| {
            conflict.object == "view:public.lowered_jobs" && conflict.field == "definition"
        }),
        "{:?}",
        result.conflicts
    );
}

fn has_definition_conflict(sql: &str, view: &str, observed: &str) -> bool {
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let views = serde_json::Map::from_iter([(
        view.to_string(),
        serde_json::json!({"materialized": false, "definition": observed}),
    )]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "views": views,
        }),
    )
    .unwrap();
    let object = format!("view:public.{view}");
    result
        .conflicts
        .iter()
        .any(|conflict| conflict.object == object && conflict.field == "definition")
}

#[test]
fn compound_order_expression_uses_input_column_evidence() {
    let sql = "CREATE TABLE jobs (id bigint, priority bigint);
        CREATE VIEW compound_jobs AS SELECT jobs.priority AS id FROM jobs ORDER BY abs(jobs.id) LIMIT 1;";
    assert!(!has_definition_conflict(
        sql,
        "compound_jobs",
        " SELECT jobs.priority AS id FROM jobs ORDER BY abs(id) LIMIT 1"
    ));
}

#[test]
fn parenthesized_order_output_alias_still_conflicts() {
    let sql = "CREATE TABLE jobs (id bigint, priority bigint);
        CREATE VIEW parenthesized_jobs AS SELECT jobs.priority AS id, jobs.id AS job_id FROM jobs ORDER BY (id) LIMIT 1;";
    assert!(has_definition_conflict(
        sql,
        "parenthesized_jobs",
        " SELECT jobs.priority AS id, jobs.id AS job_id FROM jobs ORDER BY (jobs.id) LIMIT 1"
    ));
}

#[test]
fn distinct_on_output_alias_still_conflicts() {
    let sql = "CREATE TABLE jobs (id bigint, priority bigint);
        CREATE VIEW distinct_jobs AS SELECT DISTINCT ON (jobs.id) jobs.priority AS id, jobs.id AS job_id FROM jobs;";
    assert!(has_definition_conflict(
        sql,
        "distinct_jobs",
        " SELECT DISTINCT ON (id) jobs.priority AS id, jobs.id AS job_id FROM jobs"
    ));
}

#[test]
fn distinct_on_matching_input_column_spelling_still_matches() {
    let sql = "CREATE TABLE jobs (id bigint, priority bigint);
        CREATE VIEW distinct_input_jobs AS SELECT DISTINCT ON (jobs.id) jobs.id, jobs.priority FROM jobs;";
    assert!(!has_definition_conflict(
        sql,
        "distinct_input_jobs",
        " SELECT DISTINCT ON (id) jobs.id, jobs.priority FROM jobs"
    ));
}
