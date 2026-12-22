use super::*;
use crate::on_conflict::{judge_file, judge_subcheck, Catalog};
use crate::statements::extract_sql_statement_facts;
use crate::SqlVerdictStatus;
use serde_json::json;

#[test]
fn catalog_triggers_inherit_row_triggers_and_cover_all_events() {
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
                    "relationKind": "table",
                    "partitionOf": "events",
                    "columns": {
                        "id": { "dataType": "integer", "nullable": false, "ordinalPosition": 1, "defaultExpression": null, "generated": null, "generatedExpression": null }
                    },
                    "primaryKey": { "name": "events_2026_pkey", "columns": ["id"], "deferrable": false },
                    "foreignKeys": {},
                    "checkConstraints": {},
                    "uniqueConstraints": {},
                    "indexes": {},
                    "triggers": {}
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
    let triggers = catalog_triggers(&sc);
    assert!(triggers
        .iter()
        .any(|t| t.table == "events_2026" && t.name == "parent_row"));
    assert!(!triggers
        .iter()
        .any(|t| t.table == "events_2026" && t.name == "parent_stmt"));

    let cat = Catalog {
        schema: &[],
        schema_catalog: Some(&sc),
        triggers: &triggers,
        replay_safe: &[],
        check_convergence: true,
        check_volatility: true,
        check_arbiter: true,
        check_triggers: true,
        check_generated: true,
        trigger_writes: &[],
    };
    let child_insert = extract_sql_statement_facts(
        "INSERT INTO events_2026 (id) VALUES (1) ON CONFLICT (id) DO NOTHING;",
    );
    assert!(judge_file(&child_insert, &cat)[0].1.contains("fn_row"));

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
