use super::super::supplement_from_value;
use super::check_matches;
use crate::catalog::snapshot::{SnapshotColumn, SnapshotTable};
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;
use std::collections::BTreeMap;

#[test]
fn check_matches_reconciles_single_literal_in_and_keeps_token_boundaries() {
    let sql = "
        CREATE TABLE items (
            status text NOT NULL,
            code varchar NOT NULL,
            x integer,
            xisnull boolean
        );
    ";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let relation = &state.relations[&("public".into(), "items".into())];
    let table = SnapshotTable {
        columns: Some(BTreeMap::from([
            (
                "status".into(),
                SnapshotColumn {
                    data_type: "text".into(),
                    ..Default::default()
                },
            ),
            (
                "code".into(),
                SnapshotColumn {
                    data_type: "character varying".into(),
                    ..Default::default()
                },
            ),
            (
                "x".into(),
                SnapshotColumn {
                    data_type: "integer".into(),
                    ..Default::default()
                },
            ),
            (
                "xisnull".into(),
                SnapshotColumn {
                    data_type: "boolean".into(),
                    ..Default::default()
                },
            ),
        ])),
        ..Default::default()
    };

    assert!(check_matches(
        "CHECK (status IN ('draft'))",
        "CHECK ((status = 'draft'::text))",
        relation,
        &table,
        true,
    ));
    assert!(check_matches(
        "CHECK (status NOT IN ('draft'))",
        "CHECK ((status <> 'draft'::text))",
        relation,
        &table,
        true,
    ));
    assert!(check_matches(
        "CHECK (code IN ('draft'))",
        "CHECK (((code)::text = 'draft'::text))",
        relation,
        &table,
        true,
    ));
    assert!(!check_matches(
        "CHECK (status IN ('draft'))",
        "CHECK ((status = 'published'::text))",
        relation,
        &table,
        true,
    ));
    assert!(!check_matches(
        "CHECK (x IS NULL)",
        "CHECK (xisnull)",
        relation,
        &table,
        true,
    ));
}

#[test]
fn trigger_when_predicate_keeps_token_boundaries() {
    let sql = "
        CREATE FUNCTION audit_fn() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END; $$;
        CREATE TABLE items (id integer PRIMARY KEY, a integer, aisnull boolean);
        CREATE TRIGGER trg_a BEFORE UPDATE ON items FOR EACH ROW WHEN (NEW.a IS NULL) EXECUTE FUNCTION audit_fn();
    ";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let catalog = serde_json::json!({
        "formatVersion": 2,
        "coverage": "complete",
        "schema": "public",
        "tables": {
            "items": {
                "relationKind": "table",
                "columns": {
                    "id": { "dataType": "integer", "nullable": false, "ordinalPosition": 1 },
                    "a": { "dataType": "integer", "nullable": true, "ordinalPosition": 2 },
                    "aisnull": { "dataType": "boolean", "nullable": true, "ordinalPosition": 3 }
                },
                "primaryKey": { "columns": ["id"] },
                "triggers": {
                    "trg_a": {
                        "definition": "CREATE TRIGGER trg_a BEFORE UPDATE ON items FOR EACH ROW WHEN (NEW.aisnull) EXECUTE FUNCTION audit_fn()"
                    }
                },
                "rowSecurity": { "enabled": false, "forced": false, "policies": {} }
            }
        }
    });
    let supplement = supplement_from_value(&state, Some("public"), catalog).unwrap();
    assert!(
        supplement
            .conflicts
            .iter()
            .any(|conflict| conflict.object == "trigger:public.items.trg_a"),
        "{:?}",
        supplement.conflicts
    );
}

#[test]
fn varchar_reprint_requires_the_declared_operator_path() {
    let facts = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture/predicate-alias.sql"
    )));
    let state = SchemaState::from_named_files(&[("predicate-alias.sql", &facts)]);
    let relation = state.relation("public", "contacts").unwrap();
    let observed: crate::catalog::snapshot::Snapshot = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture/predicate-overload.json"
    )))
    .unwrap();
    let table = &observed.tables["contacts"];
    let check = &relation.check_constraints["same_paid"];
    let catalog = &table.check_constraints["same_paid"].definition;
    let (predicate, no_inherit) = super::split_check_definition(catalog);
    assert!(!no_inherit);
    assert_eq!(predicate, "((phase = 'paid'::character varying))");
    assert!(check_matches(
        &check.definition,
        catalog,
        relation,
        table,
        true
    ));
    assert!(!check_matches(
        &check.definition,
        catalog,
        relation,
        table,
        false
    ));
}
