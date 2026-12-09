use super::supplement_from_value;
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn enum_evidence_follows_view_output_projections() {
    let sql = "CREATE TYPE row_state AS ENUM ('queued');
        CREATE TABLE rows_tbl (id bigint, state row_state);
        CREATE VIEW base_rows AS SELECT id, state FROM rows_tbl;
        CREATE VIEW open_rows AS SELECT id FROM base_rows WHERE state <> 'queued';";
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
                "open_rows": {
                    "materialized": false,
                    "definition": " SELECT id FROM base_rows WHERE state <> 'queued'::row_state"
                }
            },
            "enums": { "row_state": { "values": ["queued"] } }
        }),
    )
    .unwrap();
    assert!(
        !result.conflicts.iter().any(|conflict| {
            conflict.object == "view:public.open_rows" && conflict.field == "definition"
        }),
        "{:?}",
        result.conflicts
    );
}

#[test]
fn enum_evidence_follows_positional_column_aliases() {
    let sql = "CREATE TYPE row_state AS ENUM ('queued');
        CREATE TABLE rows_tbl (id bigint, state row_state);
        CREATE VIEW open_rows AS SELECT r.id FROM rows_tbl AS r(id, s) WHERE r.s <> 'queued';";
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
                "open_rows": {
                    "materialized": false,
                    "definition": " SELECT r.id FROM rows_tbl AS r(id, s) WHERE r.s <> 'queued'::row_state"
                }
            },
            "enums": { "row_state": { "values": ["queued"] } }
        }),
    )
    .unwrap();
    assert!(
        !result.conflicts.iter().any(|conflict| {
            conflict.object == "view:public.open_rows" && conflict.field == "definition"
        }),
        "{:?}",
        result.conflicts
    );
}

#[test]
fn union_arm_binding_scopes_do_not_ambiguate_reused_aliases() {
    let sql = "CREATE TYPE row_state AS ENUM ('queued');
        CREATE TABLE rows_a (id bigint, state row_state);
        CREATE TABLE rows_b (id bigint, state row_state);
        CREATE VIEW union_rows AS SELECT r.id FROM rows_a r WHERE r.state <> 'queued' UNION ALL SELECT r.id FROM rows_b r WHERE r.state <> 'queued';";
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
                "union_rows": {
                    "materialized": false,
                    "definition": " SELECT r.id FROM rows_a r WHERE r.state <> 'queued'::row_state UNION ALL SELECT r.id FROM rows_b r WHERE r.state <> 'queued'::row_state"
                }
            },
            "enums": { "row_state": { "values": ["queued"] } }
        }),
    )
    .unwrap();
    assert!(
        !result.conflicts.iter().any(|conflict| {
            conflict.object == "view:public.union_rows" && conflict.field == "definition"
        }),
        "{:?}",
        result.conflicts
    );
}
