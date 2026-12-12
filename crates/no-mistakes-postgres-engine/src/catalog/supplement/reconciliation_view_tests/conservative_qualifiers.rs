use super::super::supplement_from_value;
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

// PostgreSQL keyword expressions stop being column references once unqualified.
#[test]
fn keyword_column_spellings_keep_their_qualifier() {
    let sql = "CREATE TABLE jobs (id bigint, current_schema text);
        CREATE VIEW job_ids AS SELECT current_schema FROM jobs;";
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
                    "definition": "SELECT jobs.current_schema FROM jobs"
                }
            }
        }),
    )
    .unwrap();
    // The bare migration spelling is the keyword expression, not the column;
    // stripping the qualifier would hide that semantic difference.
    assert!(result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.job_ids" && conflict.field == "definition"
    }));
}

#[test]
fn nested_subquery_qualifier_over_a_replayed_view_still_conflicts() {
    let sql = "CREATE TABLE jobs (id bigint);
        CREATE VIEW job_ids AS SELECT id FROM jobs;
        CREATE VIEW picked_ids AS SELECT (SELECT id FROM job_ids LIMIT 1) AS picked_id FROM jobs;";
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
                "picked_ids": {
                    "materialized": false,
                    "definition": " SELECT (SELECT job_ids.id FROM job_ids LIMIT 1) AS picked_id FROM jobs"
                }
            }
        }),
    )
    .unwrap();
    // Nested qualifiers survive conservative normalization: a bare inner name could
    // bind to an enclosing query, so the spelling difference stays a conflict.
    assert!(result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.picked_ids" && conflict.field == "definition"
    }));
}

#[test]
fn correlated_subquery_qualifier_over_a_replayed_view_still_conflicts() {
    let sql = "CREATE TABLE jobs (id bigint);
        CREATE TABLE job_codes (code text);
        CREATE VIEW picked_ids AS SELECT (SELECT id FROM job_codes LIMIT 1) AS picked_id FROM jobs;";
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
                    "definition": " SELECT (SELECT job_codes.id FROM job_codes LIMIT 1) AS picked_id FROM jobs"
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
fn joined_column_qualifiers_still_conflict() {
    let sql = "CREATE TABLE jobs (id bigint, account_id bigint);
        CREATE TABLE accounts (id bigint);
        CREATE VIEW joined_ids AS SELECT jobs.id FROM jobs JOIN accounts ON accounts.id = jobs.account_id;";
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
                "joined_ids": {
                    "materialized": false,
                    "definition": " SELECT id FROM jobs JOIN accounts ON accounts.id = jobs.account_id"
                }
            }
        }),
    )
    .unwrap();
    assert!(result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.joined_ids" && conflict.field == "definition"
    }));
}

#[test]
fn derived_table_source_blocks_stripping() {
    let sql = "CREATE TABLE jobs (id bigint);
        CREATE VIEW job_ids AS SELECT id FROM (SELECT id FROM jobs) AS inner_jobs;";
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
                    "definition": " SELECT inner_jobs.id FROM (SELECT id FROM jobs) AS inner_jobs"
                }
            }
        }),
    )
    .unwrap();
    // A derived table is an unknown source, so the qualifier stays and the
    // spelling difference remains a conflict.
    assert!(
        result.conflicts.iter().any(|conflict| {
            conflict.object == "view:public.job_ids" && conflict.field == "definition"
        }),
        "{:?}",
        result.conflicts
    );
}

mod cte;
