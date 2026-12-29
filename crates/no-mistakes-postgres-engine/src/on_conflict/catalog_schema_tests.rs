use super::*;
use crate::on_conflict::{catalog_triggers, judge_file, Catalog};
use crate::prepared::sql::{project, SqlDemand};
use serde_json::json;
use std::path::Path;
use std::sync::Arc;

const DEMAND: SqlDemand = SqlDemand {
    postgres_body_bounds: false,
    postgres_bounds: false,
    postgres_catalog_usage: false,
    postgres_duplicate_keyed_lookups: false,
    postgres_grouping: false,
    postgres_resolved_queries: false,
    postgres_index_probes: false,
    postgres_json_writes: false,
    postgres_lock_inventory: false,
    postgres_query_complexity: false,
    postgres_sql_failure_lines: false,
    postgres_view_uses: false,
};

fn project_sql(name: &str, sql: &str) -> (crate::SqlSchemaFileFacts, crate::SqlStatementFileFacts) {
    let source: Arc<str> = Arc::from(sql);
    let (_, schema, stmts, _, _) = project::<()>(
        Path::new(name),
        Ok(source),
        &DEMAND,
        true,
        true,
        false,
        |_| None,
    );
    (
        schema.unwrap().unwrap().as_ref().clone(),
        stmts.unwrap().unwrap().as_ref()[0].clone(),
    )
}

#[test]
fn inline_table_events_are_position_ordered_and_incomplete_tables_are_known() {
    let sc = SchemaCatalog::from_json_value(
        "<test>",
        json!({
            "formatVersion": 2,
            "coverage": "complete",
            "currentDatabase": "app_db",
            "schema": "public",
            "tables": {
                "subquery_gen": {
                    "relationKind": "table",
                    "columns": {
                        "id": { "dataType": "integer", "nullable": false, "ordinalPosition": 1, "defaultExpression": null, "generated": null, "generatedExpression": null },
                        "note": { "dataType": "text", "nullable": false, "ordinalPosition": 2, "defaultExpression": null, "generated": null, "generatedExpression": null },
                        "bad_key": { "dataType": "integer", "nullable": false, "ordinalPosition": 3, "defaultExpression": null, "generated": "stored", "generatedExpression": "(SELECT 1)" }
                    },
                    "primaryKey": { "name": "subquery_gen_pkey", "columns": ["id"], "deferrable": false },
                    "foreignKeys": {},
                    "checkConstraints": {},
                    "uniqueConstraints": {},
                    "indexes": {},
                    "triggers": {
                        "touch": { "definition": "CREATE TRIGGER touch BEFORE UPDATE ON public.subquery_gen FOR EACH ROW EXECUTE FUNCTION fn_touch()" }
                    }
                }
            },
            "functions": {},
            "enums": {},
            "views": {
                "events_view": {
                    "materialized": false,
                    "definition": " SELECT id FROM subquery_gen;",
                    "columns": { "id": { "dataType": "integer", "ordinalPosition": 1 } }
                }
            },
            "extensions": {}
        }),
    )
    .unwrap();
    assert!(parse_generated_sources(Some("(SELECT 1)")).is_err());
    assert!(is_catalog_view(&sc, "public.events_view"));
    assert!(strip_database_prefix("a.b.c.events", &sc).is_none());

    let (inline_schema, inline_stmts) = project_sql(
        "001.sql",
        "CREATE TABLE public.temp_batch (id int PRIMARY KEY, raw int, obsolete int);
         ALTER TABLE temp_batch DROP COLUMN obsolete;
         ALTER TABLE temp_batch ADD COLUMN derived int GENERATED ALWAYS AS (raw + 1) STORED;
         INSERT INTO temp_batch (id, raw) VALUES (1, 2) ON CONFLICT (derived) DO UPDATE SET raw = EXCLUDED.raw;
         ALTER TABLE temp_batch DROP COLUMN derived;
         CREATE TABLE dropped_later (id int PRIMARY KEY);
         INSERT INTO dropped_later (id) VALUES (1) ON CONFLICT (id) DO NOTHING;
         DROP TABLE dropped_later;
         INSERT INTO dropped_later (id) VALUES (2) ON CONFLICT (id) DO NOTHING;
         CREATE TABLE as_select_batch AS SELECT 1 AS id, 'a'::text AS note;
         INSERT INTO as_select_batch (id) VALUES (1) ON CONFLICT (id) DO NOTHING;
         INSERT INTO as_select_batch (id, note) VALUES (1, 'b') ON CONFLICT (derived_key) DO UPDATE SET note = EXCLUDED.note;
         INSERT INTO app_db.public.subquery_gen (id, note) VALUES (1, 'a') ON CONFLICT (bad_key) DO UPDATE SET note = EXCLUDED.note;",
    );
    let triggers = catalog_triggers(&sc);
    let replay_safe = ["fn_touch".to_string()];
    let writes = [("fn_touch".to_string(), vec!["note".to_string()])];
    let mut cat = Catalog {
        schema: &[inline_schema],
        schema_catalog: Some(&sc),
        triggers: &triggers,
        replay_safe: &replay_safe,
        check_convergence: true,
        check_volatility: true,
        check_arbiter: true,
        check_triggers: true,
        check_generated: true,
        trigger_writes: &writes,
        replays: None,
    };
    let findings = judge_file(&inline_stmts, &cat);
    assert_eq!(findings.len(), 4, "{findings:#?}");
    assert!(findings[0].1.contains("generated arbiter derived"));
    assert_eq!(findings[1].0, 9);
    assert!(findings[1].1.contains("dropped_later is missing"));
    assert!(findings[2]
        .1
        .contains("cannot prove source columns of generated arbiter derived_key"));
    assert!(findings[3]
        .1
        .contains("cannot prove source columns of generated arbiter bad_key"));

    cat.check_generated = false;
    let (_, stmt2) = project_sql(
        "002.sql",
        "INSERT INTO app_db.public.subquery_gen (id, note) VALUES (1, 'a') ON CONFLICT (bad_key) DO UPDATE SET note = EXCLUDED.note;",
    );
    assert!(judge_file(&stmt2, &cat)[0]
        .1
        .contains("cannot prove source columns of generated arbiter bad_key"));
}
