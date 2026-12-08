use super::{supplement_from_file, tests::fixture_root, CatalogTreatment};
use crate::{test_support::FsSources, SchemaState};
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn matching_expression_index_retains_observed_state_and_ordering_support() {
    let root = fixture_root();
    let name = "expression-index.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let result =
        supplement_from_file(&state, None, &root, "expression-index.json", &FsSources).unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    assert!(result.has_database_index_state("contacts"));
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    let index = catalog
        .table("contacts")
        .unwrap()
        .indexes
        .iter()
        .find(|index| index.name == "idx_contacts__account_email_lower")
        .unwrap();
    assert!(index.valid && index.ready && index.live);
    assert_eq!(index.keys[1].column, None);
    assert_eq!(index.keys[1].expression, "lower(email)");
    assert!(index.keys[1].ordering_supported);
}

#[test]
fn reconciles_generated_text_membership_check() {
    let root = fixture_root().join("../catalog-generation/all-rules");
    let name = "schema.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let result = supplement_from_file(
        &state,
        Some("catalog_demo"),
        &root,
        "schema.json",
        &FsSources,
    )
    .unwrap();
    assert!(
        !result.conflicts.iter().any(|conflict| {
            conflict.object == "constraint:catalog_demo.invoices.invoices_status_check"
        }),
        "{:?}",
        result.conflicts
    );
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    assert_eq!(
        catalog.table("invoices").unwrap().check_constraints[0].name,
        "invoices_status_check"
    );
}

#[test]
fn membership_checks_with_different_literals_casts_or_types_still_conflict() {
    let root = fixture_root();
    let name = "membership-drift.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let result =
        supplement_from_file(&state, None, &root, "membership-drift.json", &FsSources).unwrap();
    let conflicts: Vec<_> = result
        .conflicts
        .iter()
        .map(|conflict| conflict.object.as_str())
        .collect();
    assert_eq!(
        conflicts,
        [
            "constraint:public.entries.changed_cast",
            "constraint:public.entries.changed_literals",
            "constraint:public.entries.non_text_membership",
        ]
    );
}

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
fn completed_partition_index_after_detach_keeps_proof_and_reports_drift() {
    let sql = "
        CREATE TABLE p (id bigint NOT NULL) PARTITION BY RANGE (id);
        CREATE TABLE p1 PARTITION OF p FOR VALUES FROM (1) TO (100);
        CREATE TABLE p2 PARTITION OF p FOR VALUES FROM (100) TO (200);
        CREATE INDEX p_idx ON ONLY p (id);
        ALTER TABLE p DETACH PARTITION p1;
        CREATE INDEX p2_idx ON p2 (id);
        ALTER INDEX p_idx ATTACH PARTITION p2_idx;
    ";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let p = state.relation("public", "p").unwrap();
    assert!(p.indexes["p_idx"].proven);

    let drifted = super::supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "p": {
                    "relationKind": "partitioned table",
                    "columns": { "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 } },
                    "physicalPartition": { "key": "RANGE (id)", "defaultOnly": false },
                    "indexes": {
                        "p_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX p_idx ON public.p USING btree (id DESC)",
                            "keys": [{ "column": "id", "expression": "id", "descending": true, "orderingSupported": true }],
                            "valid": true, "ready": true, "live": true
                        }
                    }
                },
                "p2": {
                    "partitionOf": "p",
                    "columns": { "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 } },
                    "indexes": {
                        "p2_idx": {
                            "accessMethod": "btree",
                            "definition": "CREATE INDEX p2_idx ON public.p2 USING btree (id DESC)",
                            "keys": [{ "column": "id", "expression": "id", "descending": true, "orderingSupported": true }],
                            "partitionOf": "p_idx",
                            "valid": true, "ready": true, "live": true
                        }
                    }
                }
            }
        }),
    )
    .unwrap();
    assert!(
        drifted
            .conflicts
            .iter()
            .any(|c| c.object == "index:public.p.p_idx" && c.field == "structure"),
        "{:?}",
        drifted.conflicts
    );
}

#[test]
fn local_unqualified_overload_in_generated_expression_still_reports_drift() {
    let sql = "
        CREATE FUNCTION public.lower(varchar) RETURNS text[] LANGUAGE sql IMMUTABLE AS $$ SELECT ARRAY[$1::text] $$;
        CREATE TABLE public.t (
            prefix text,
            handle varchar(20),
            flag boolean GENERATED ALWAYS AS ((prefix || lower(handle)) IS NULL) STORED
        );
    ";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let drifted = super::supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "t": {
                    "columns": {
                        "prefix": { "dataType": "text", "nullable": true, "ordinalPosition": 1 },
                        "handle": { "dataType": "character varying(20)", "nullable": true, "ordinalPosition": 2 },
                        "flag": {
                            "dataType": "boolean",
                            "nullable": true,
                            "ordinalPosition": 3,
                            "generated": "stored",
                            "generatedExpression": "((prefix || (lower(handle))::text) IS NULL)"
                        }
                    }
                }
            }
        }),
    )
    .unwrap();
    assert!(
        drifted
            .conflicts
            .iter()
            .any(|c| c.object == "column:public.t.flag" && c.field == "generatedExpression"),
        "{:?}",
        drifted.conflicts
    );
}
