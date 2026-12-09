use super::supplement_from_value;
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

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
fn order_by_comparison_evidence_matches_generated_enum_casts() {
    let sql = "CREATE TYPE row_state AS ENUM ('queued');
        CREATE TABLE rows_tbl (id bigint, state row_state);
        CREATE VIEW ordered_rows AS SELECT id FROM rows_tbl ORDER BY state <> 'queued';";
    assert!(!has_definition_conflict(
        sql,
        "ordered_rows",
        " SELECT id FROM rows_tbl ORDER BY state <> 'queued'::row_state"
    ));
}

#[test]
fn correlated_outer_evidence_matches_generated_enum_casts() {
    let sql = "CREATE TYPE row_state AS ENUM ('queued');
        CREATE TABLE rows_tbl (id bigint, state row_state);
        CREATE VIEW outer_rows AS SELECT id FROM rows_tbl r WHERE EXISTS (SELECT 1 WHERE r.state <> 'queued');";
    assert!(!has_definition_conflict(
        sql,
        "outer_rows",
        " SELECT id FROM rows_tbl r WHERE EXISTS (SELECT 1 WHERE r.state <> 'queued'::row_state)"
    ));
}

#[test]
fn using_column_evidence_matches_generated_enum_casts() {
    let sql = "CREATE TYPE row_state AS ENUM ('queued');
        CREATE TABLE rows_tbl (id bigint, state row_state);
        CREATE VIEW merged_rows AS SELECT a.id FROM rows_tbl a JOIN rows_tbl b USING (state) WHERE state <> 'queued';";
    assert!(!has_definition_conflict(
        sql,
        "merged_rows",
        " SELECT a.id FROM rows_tbl a JOIN rows_tbl b USING (state) WHERE state <> 'queued'::row_state"
    ));
}

#[test]
fn unmerged_duplicate_column_evidence_still_conflicts() {
    let sql = "CREATE TYPE row_state AS ENUM ('queued');
        CREATE TABLE rows_a (id bigint, state row_state);
        CREATE TABLE rows_b (id bigint, state row_state);
        CREATE VIEW duplicate_rows AS SELECT a.id FROM rows_a a JOIN rows_b b ON a.id = b.id WHERE state <> 'queued';";
    assert!(has_definition_conflict(
        sql,
        "duplicate_rows",
        " SELECT a.id FROM rows_a a JOIN rows_b b ON a.id = b.id WHERE state <> 'queued'::row_state"
    ));
}

#[test]
fn correlated_inner_columns_shadow_outer_enum_evidence() {
    let sql = "CREATE TYPE row_state AS ENUM ('queued');
        CREATE TABLE rows_tbl (id bigint, state row_state);
        CREATE TABLE plain_tbl (state text);
        CREATE VIEW shadowed_rows AS SELECT id FROM rows_tbl r WHERE EXISTS (SELECT 1 FROM plain_tbl p WHERE state <> 'queued');";
    assert!(has_definition_conflict(
        sql,
        "shadowed_rows",
        " SELECT id FROM rows_tbl r WHERE EXISTS (SELECT 1 FROM plain_tbl p WHERE state <> 'queued'::row_state)"
    ));
}

#[test]
fn correlated_inner_qualifiers_shadow_outer_enum_evidence() {
    let sql = "CREATE TYPE row_state AS ENUM ('queued');
        CREATE TABLE rows_tbl (id bigint, state row_state);
        CREATE TABLE plain_tbl (state text);
        CREATE VIEW qualified_shadowed_rows AS SELECT id FROM rows_tbl r WHERE EXISTS (SELECT 1 FROM plain_tbl r WHERE r.state <> 'queued');";
    assert!(has_definition_conflict(
        sql,
        "qualified_shadowed_rows",
        " SELECT id FROM rows_tbl r WHERE EXISTS (SELECT 1 FROM plain_tbl r WHERE r.state <> 'queued'::row_state)"
    ));
}
