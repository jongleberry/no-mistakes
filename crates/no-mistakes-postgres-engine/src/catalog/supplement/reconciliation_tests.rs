use super::{static_projection, supplement_from_file, tests::fixture_root, CatalogTreatment};
use crate::{test_support::FsSources, SchemaState};
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn matching_trigger_produces_no_conflict_and_changed_trigger_conflicts() {
    let matching_sql = "CREATE FUNCTION audit_fn() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END; $$;
        CREATE TABLE orders (id uuid PRIMARY KEY);
        CREATE TRIGGER audit_orders AFTER INSERT ON orders FOR EACH ROW EXECUTE FUNCTION audit_fn();";
    let facts = extract_migration_facts(matching_sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let matching = super::supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "functions": {
                "audit_fn()": {
                    "definition": "CREATE OR REPLACE FUNCTION public.audit_fn() RETURNS trigger LANGUAGE plpgsql AS $function$ BEGIN RETURN NEW; END; $function$",
                    "returnsSet": false
                }
            },
            "tables": {
                "orders": {
                    "columns": { "id": { "dataType": "uuid", "nullable": false, "ordinalPosition": 1 } },
                    "primaryKey": { "columns": ["id"] },
                    "indexes": { "orders_pkey": { "unique": true, "primary": true, "constraintBacked": true, "valid": true, "ready": true, "accessMethod": "btree", "keys": [{ "column": "id", "expression": "id" }] } },
                    "triggers": { "audit_orders": { "definition": "CREATE TRIGGER audit_orders AFTER INSERT ON public.orders FOR EACH ROW EXECUTE FUNCTION public.audit_fn()" } }
                }
            }
        }),
    )
    .unwrap();
    assert!(matching.conflicts.is_empty(), "{:?}", matching.conflicts);

    let drifted = super::supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "functions": {
                "audit_fn()": {
                    "definition": "CREATE OR REPLACE FUNCTION public.audit_fn() RETURNS trigger LANGUAGE plpgsql AS $function$ BEGIN RETURN NEW; END; $function$",
                    "returnsSet": false
                }
            },
            "tables": {
                "orders": {
                    "columns": { "id": { "dataType": "uuid", "nullable": false, "ordinalPosition": 1 } },
                    "primaryKey": { "columns": ["id"] },
                    "indexes": { "orders_pkey": { "unique": true, "primary": true, "constraintBacked": true, "valid": true, "ready": true, "accessMethod": "btree", "keys": [{ "column": "id", "expression": "id" }] } },
                    "triggers": { "audit_orders": { "definition": "CREATE TRIGGER audit_orders BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.audit_fn()" } }
                }
            }
        }),
    )
    .unwrap();
    assert_eq!(
        drifted
            .conflicts
            .iter()
            .map(|c| c.object.as_str())
            .collect::<Vec<_>>(),
        ["trigger:public.orders.audit_orders"]
    );
}

#[test]
fn proven_rls_preserves_sql_state_and_reports_row_security_conflict() {
    let sql = "CREATE TABLE accounts (id uuid PRIMARY KEY);
        ALTER TABLE accounts ENABLE ROW LEVEL SECURITY;";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let result = super::supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "accounts": {
                    "columns": { "id": { "dataType": "uuid", "nullable": false, "ordinalPosition": 1 } },
                    "primaryKey": { "columns": ["id"] },
                    "indexes": { "accounts_pkey": { "unique": true, "primary": true, "constraintBacked": true, "valid": true, "ready": true, "accessMethod": "btree", "keys": [{ "column": "id", "expression": "id" }] } },
                    "rowSecurity": { "enabled": false, "forced": false, "policies": {} }
                }
            }
        }),
    )
    .unwrap();
    assert!(
        result
            .conflicts
            .iter()
            .any(|c| c.field == "rowSecurity" && c.object == "table:public.accounts"),
        "{:?}",
        result.conflicts
    );
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    assert!(catalog.relation_row_security("accounts").unwrap().enabled);
}
#[test]
fn separate_and_merged_check_operators_report_constraint_drift() {
    let sql = "CREATE TABLE flags_tbl (id bigint PRIMARY KEY, flags integer, mask integer, CONSTRAINT flags_check CHECK ((flags # -mask) > 0));";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let result = super::supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "flags_tbl": {
                    "columns": {
                        "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 },
                        "flags": { "dataType": "integer", "nullable": true, "ordinalPosition": 2 },
                        "mask": { "dataType": "integer", "nullable": true, "ordinalPosition": 3 }
                    },
                    "primaryKey": { "columns": ["id"] },
                    "indexes": { "flags_tbl_pkey": { "unique": true, "primary": true, "constraintBacked": true, "valid": true, "ready": true, "accessMethod": "btree", "keys": [{ "column": "id", "expression": "id" }] } },
                    "checkConstraints": { "flags_check": { "definition": "CHECK (((flags #- mask) > 0))", "validated": true } }
                }
            }
        }),
    )
    .unwrap();
    assert!(
        result
            .conflicts
            .iter()
            .any(|c| c.object == "constraint:public.flags_tbl.flags_check"),
        "{:?}",
        result.conflicts
    );
}

#[test]
fn conditional_foreign_replacement_and_policy_cascade_reconcile_with_live_catalog() {
    let root = fixture_root().join("foreign-partition");
    let names = ["conditional-replacement.sql", "policy-cascade.sql"];
    let facts = names
        .map(|name| extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap()));
    let state = SchemaState::from_named_files(&[(names[0], &facts[0]), (names[1], &facts[1])]);
    let replay = static_projection(&state, Some("public")).unwrap();
    for (table, expected) in [
        ("events", None),
        ("isolated", Some(true)),
        ("recreated", Some(true)),
    ] {
        let partition = replay.table(table).unwrap().partition_key.as_ref().unwrap();
        assert_eq!(partition.default_leaf_only, expected, "{table}");
    }
    assert!(!state
        .relation("public", "accounts")
        .unwrap()
        .coverage
        .rls
        .is_proven());
    assert!(state
        .relation("public", "local_accounts")
        .unwrap()
        .coverage
        .rls
        .is_proven());

    assert!(state.relation("public", "missing_remote").is_none());
    let optional_remote = state.relation("public", "optional_remote").unwrap();
    assert!(optional_remote.coverage.partitions.allows_only_removal());

    let result = supplement_from_file(
        &state,
        Some("public"),
        &root,
        "replacement-catalog.json",
        &FsSources,
    )
    .unwrap();
    assert!(
        result
            .conflicts
            .iter()
            .all(|entry| entry.field != "rowSecurity"),
        "{:?}",
        result.conflicts
    );
    let catalog = result.project(CatalogTreatment::Database).unwrap();
    assert!(catalog
        .relation_row_security("accounts")
        .unwrap()
        .policies
        .is_empty());
    assert!(catalog
        .relation_row_security("local_accounts")
        .unwrap()
        .policies
        .contains_key("visible_local"));
}
