use super::*;
use crate::on_conflict::{
    judge_file, judge_file_with_prepared_triggers, judge_subcheck, Catalog, InstalledTriggers,
};
use crate::statements::extract_sql_statement_facts;
use crate::SqlVerdictStatus;
use serde_json::json;
use std::path::PathBuf;

#[test]
fn catalog_triggers_dedup_partition_copies_and_end_descendants_on_drop_and_replace() {
    let sc = SchemaCatalog::from_json_value(
        "<test>",
        json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "events": {
                    "relationKind": "partitioned table",
                    "columns": {
                        "id": { "dataType": "integer", "nullable": false, "ordinalPosition": 1, "defaultExpression": null, "generated": null, "generatedExpression": null }
                    },
                    "primaryKey": { "name": "events_pkey", "columns": ["id"], "deferrable": false },
                    "foreignKeys": {},
                    "checkConstraints": {},
                    "uniqueConstraints": {},
                    "indexes": {},
                    "triggers": {
                        "parent_row": { "definition": "CREATE TRIGGER parent_row BEFORE INSERT OR UPDATE OF id OR DELETE OR TRUNCATE ON public.events FOR EACH ROW EXECUTE FUNCTION fn_row()" },
                        "parent_stmt": { "definition": "CREATE TRIGGER parent_stmt AFTER INSERT ON public.events FOR EACH STATEMENT EXECUTE FUNCTION fn_stmt()" }
                    },
                    "omittedPartitionLeaves": 0
                },
                "events_2026": {
                    "relationKind": "partitioned table",
                    "partitionOf": "events",
                    "columns": {
                        "id": { "dataType": "integer", "nullable": false, "ordinalPosition": 1, "defaultExpression": null, "generated": null, "generatedExpression": null }
                    },
                    "primaryKey": { "name": "events_2026_pkey", "columns": ["id"], "deferrable": false },
                    "foreignKeys": {},
                    "checkConstraints": {},
                    "uniqueConstraints": {},
                    "indexes": {},
                    "triggers": {
                        "parent_row": { "definition": "CREATE TRIGGER parent_row BEFORE INSERT OR UPDATE OF id OR DELETE OR TRUNCATE ON public.events_2026 FOR EACH ROW EXECUTE FUNCTION fn_row()" }
                    }
                },
                "events_2026_q1": {
                    "relationKind": "table",
                    "partitionOf": "events_2026",
                    "columns": {
                        "id": { "dataType": "integer", "nullable": false, "ordinalPosition": 1, "defaultExpression": null, "generated": null, "generatedExpression": null }
                    },
                    "primaryKey": { "name": "events_2026_q1_pkey", "columns": ["id"], "deferrable": false },
                    "foreignKeys": {},
                    "checkConstraints": {},
                    "uniqueConstraints": {},
                    "indexes": {},
                    "triggers": {
                        "parent_row": { "definition": "CREATE TRIGGER parent_row BEFORE INSERT OR UPDATE OF id OR DELETE OR TRUNCATE ON public.events_2026_q1 FOR EACH ROW EXECUTE FUNCTION fn_row()" },
                        "leaf_own": { "definition": "CREATE TRIGGER leaf_own BEFORE INSERT ON public.events_2026_q1 FOR EACH ROW EXECUTE FUNCTION fn_leaf_safe()" }
                    }
                },
                "orphan_leaf": {
                    "relationKind": "table",
                    "partitionOf": "other_schema.events",
                    "columns": {
                        "id": { "dataType": "integer", "nullable": false, "ordinalPosition": 1, "defaultExpression": null, "generated": null, "generatedExpression": null }
                    },
                    "primaryKey": { "name": "orphan_leaf_pkey", "columns": ["id"], "deferrable": false },
                    "foreignKeys": {},
                    "checkConstraints": {},
                    "uniqueConstraints": {},
                    "indexes": {},
                    "triggers": {}
                }
            },
            "functions": {},
            "enums": {},
            "views": {
                "events_view": {
                    "materialized": false,
                    "definition": " SELECT id FROM events;",
                    "columns": { "id": { "dataType": "integer", "ordinalPosition": 1 } }
                }
            },
            "extensions": {}
        }),
    )
    .unwrap();
    let mut triggers = catalog_triggers(&sc);
    assert_eq!(triggers.len(), 5);

    let mut sql_file = extract_sql_statement_facts(
        "INSERT INTO events_2026_q1 (id) VALUES (1) ON CONFLICT (id) DO NOTHING;
         CREATE OR REPLACE TRIGGER parent_row BEFORE INSERT ON events FOR EACH ROW EXECUTE FUNCTION fn_replaced_safe();
         INSERT INTO events_2026_q1 (id) VALUES (2) ON CONFLICT (id) DO NOTHING;
         DROP TRIGGER parent_row ON events;
         INSERT INTO events_2026_q1 (id) VALUES (3) ON CONFLICT (id) DO NOTHING;
         CREATE TRIGGER parent_row BEFORE INSERT ON events FOR EACH ROW EXECUTE FUNCTION fn_recreated();
         INSERT INTO events_2026_q1 (id) VALUES (4) ON CONFLICT (id) DO NOTHING;",
    );
    sql_file.path = PathBuf::from("001.sql");
    for mut tr in sql_file.triggers.clone() {
        tr.source_path = PathBuf::from("001.sql");
        triggers.push(tr);
    }

    let allow = vec!["fn_replaced_safe".to_string(), "fn_leaf_safe".to_string()];
    let cat = Catalog {
        schema: &[],
        schema_catalog: Some(&sc),
        triggers: &triggers,
        replay_safe: &allow,
        check_convergence: true,
        check_volatility: true,
        check_arbiter: true,
        check_triggers: true,
        check_generated: true,
        trigger_writes: &[],
        replays: None,
    };
    let installed = InstalledTriggers::with_schema_catalog(&triggers, Some(&sc));
    // Before line 2 replace: parent_row (counted once across 3 levels!) + leaf_own = 2 active triggers.
    assert_eq!(
        installed
            .at(std::path::Path::new("001.sql"), (1, 1), "events_2026_q1")
            .count(),
        2
    );
    // After line 4 drop and before line 6 recreate: only leaf_own remains active on events_2026_q1.
    assert_eq!(
        installed
            .at(std::path::Path::new("001.sql"), (5, 1), "events_2026_q1")
            .count(),
        1
    );
    let findings = judge_file_with_prepared_triggers(&sql_file, &cat, Some(&installed));
    assert_eq!(findings.len(), 2, "{findings:#?}");
    assert_eq!(findings[0].1, 1);
    assert!(findings[0].2.contains("fn_row"));
    assert_eq!(findings[1].1, 7);
    assert!(findings[1].2.contains("fn_recreated"));

    let orphan_insert = extract_sql_statement_facts(
        "INSERT INTO orphan_leaf (id) VALUES (1) ON CONFLICT (id) DO NOTHING;",
    );
    assert!(judge_file(&orphan_insert, &cat)[0]
        .1
        .contains("partition parent other_schema.events is missing"));
    assert_eq!(
        judge_subcheck("trigger-replay", &orphan_insert, &cat).status,
        SqlVerdictStatus::Abstain
    );
}
