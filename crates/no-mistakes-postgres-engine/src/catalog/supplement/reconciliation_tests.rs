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
    assert!(
        !result
            .conflicts
            .iter()
            .any(|conflict| conflict.object == "view:catalog_demo.open_orders"),
        "{:?}",
        result.conflicts
    );
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    assert!(catalog.view_relation("open_orders").is_some());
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

fn object_replay_state() -> SchemaState {
    let sql = "CREATE TYPE job_state AS ENUM ('queued', 'done');
        CREATE FUNCTION rank_job_state(state PUBLIC.job_state) RETURNS integer LANGUAGE sql IMMUTABLE AS $$ SELECT 1 $$;
        CREATE TABLE job_rows (id bigint NOT NULL, state job_state);
        CREATE VIEW job_row_ids AS SELECT id FROM PUBLIC.job_rows;
        CREATE MATERIALIZED VIEW job_row_summary AS SELECT id FROM job_rows;
        CREATE UNIQUE INDEX job_row_summary_id_idx ON job_row_summary(id);";
    let facts = extract_migration_facts(sql);
    SchemaState::from_named_files(&[("objects.sql", &facts)])
}

fn object_catalog_extra(
    functions: serde_json::Value,
    enums: serde_json::Value,
    views: serde_json::Value,
) -> serde_json::Value {
    serde_json::json!({
        "formatVersion": 2,
        "coverage": "complete",
        "schema": "public",
        "tables": {
            "job_rows": {
                "columns": {
                    "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 },
                    "state": { "dataType": "job_state", "nullable": true, "ordinalPosition": 2 }
                },
                "rowSecurity": { "enabled": false, "forced": false, "policies": {} },
                "indexes": {}
            }
        },
        "functions": functions,
        "enums": enums,
        "views": views
    })
}

#[test]
fn replayed_objects_missing_from_catalog_conflict_and_follow_treatment() {
    let state = object_replay_state();
    let result = super::supplement_from_value(
        &state,
        Some("public"),
        object_catalog_extra(
            serde_json::json!({}),
            serde_json::json!({}),
            serde_json::json!({}),
        ),
    )
    .unwrap();
    let objects: Vec<_> = result
        .conflicts
        .iter()
        .map(|conflict| (conflict.object.as_str(), conflict.field))
        .collect();
    assert_eq!(
        objects,
        [
            ("view:public.job_row_ids", "presence"),
            ("view:public.job_row_summary", "presence"),
            (
                "function:public.rank_job_state(public.job_state)",
                "presence"
            ),
            ("enum:public.job_state", "presence"),
        ]
    );
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    assert_eq!(sql.enums().count(), 1);
    assert_eq!(sql.functions().count(), 1);
    assert_eq!(sql.views().count(), 2);
    let database = result.project(CatalogTreatment::Database).unwrap();
    assert_eq!(database.enums().count(), 0);
    assert_eq!(database.functions().count(), 0);
    assert_eq!(database.views().count(), 0);
    let skipped = result.project(CatalogTreatment::Skip).unwrap();
    assert_eq!(skipped.enums().count(), 0);
    assert_eq!(skipped.functions().count(), 0);
    assert_eq!(skipped.views().count(), 0);
    assert!(!skipped.skipped().is_empty());
}

#[test]
fn matching_replayed_objects_do_not_conflict() {
    let state = object_replay_state();
    let result = super::supplement_from_value(
        &state,
        Some("public"),
        object_catalog_extra(
            serde_json::json!({
                "rank_job_state(job_state)": {
                    "definition": "CREATE OR REPLACE FUNCTION public.rank_job_state(state job_state)\n RETURNS integer\n LANGUAGE sql\n IMMUTABLE\nAS $function$ SELECT 1 $function$",
                    "returnsSet": false
                }
            }),
            serde_json::json!({ "job_state": { "values": ["queued", "done"] } }),
            serde_json::json!({
                "job_row_ids": { "materialized": false, "definition": "SELECT id FROM job_rows" },
                "job_row_summary": { "materialized": true, "definition": "SELECT id FROM job_rows" }
            }),
        ),
    )
    .unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    assert!(catalog
        .view_relation("job_row_summary")
        .unwrap()
        .indexes
        .is_none());
}

#[test]
fn replayed_object_drift_conflicts_by_identity() {
    let state = object_replay_state();
    let result = super::supplement_from_value(
        &state,
        Some("public"),
        object_catalog_extra(
            serde_json::json!({
                "rank_job_state(job_state)": {
                    "definition": "CREATE OR REPLACE FUNCTION public.rank_job_state(state job_state)\n RETURNS integer\n LANGUAGE sql\n IMMUTABLE\nAS $function$ SELECT 2 $function$",
                    "returnsSet": true
                }
            }),
            serde_json::json!({ "job_state": { "values": ["queued", "canceled"] } }),
            serde_json::json!({
                "job_row_ids": { "materialized": false, "definition": "SELECT state FROM job_rows" },
                "job_row_summary": { "materialized": false, "definition": "SELECT id FROM job_rows" }
            }),
        ),
    )
    .unwrap();
    let fields: Vec<_> = result
        .conflicts
        .iter()
        .map(|conflict| (conflict.object.as_str(), conflict.field))
        .collect();
    assert_eq!(
        fields,
        [
            ("view:public.job_row_ids", "definition"),
            ("view:public.job_row_summary", "relationKind"),
            (
                "function:public.rank_job_state(public.job_state)",
                "definition"
            ),
            (
                "function:public.rank_job_state(public.job_state)",
                "returnsSet"
            ),
            ("enum:public.job_state", "values"),
        ]
    );
}

#[test]
fn observed_table_replacing_replayed_view_conflicts_and_projects_database_table() {
    let state = object_replay_state();
    let mut catalog = object_catalog_extra(
        serde_json::json!({}),
        serde_json::json!({}),
        serde_json::json!({}),
    );
    catalog["tables"]["job_row_ids"] = serde_json::json!({
        "columns": { "id": { "dataType": "bigint", "nullable": false, "ordinalPosition": 1 } },
        "indexes": {}
    });
    let result = super::supplement_from_value(&state, Some("public"), catalog).unwrap();
    assert!(result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.job_row_ids"
            && conflict.field == "relationKind"
            && conflict.catalog_value == "table"
    }));
    let database = result.project(CatalogTreatment::Database).unwrap();
    assert!(database.view_relation("job_row_ids").is_none());
    assert!(database.table("job_row_ids").is_some());
}

#[test]
fn scoped_observation_reconciles_objects_in_a_multischema_projection() {
    let migration = "CREATE TYPE public.shared_state AS ENUM ('queued', 'done');
        CREATE FUNCTION public.use_shared_state(state shared_state) RETURNS integer LANGUAGE sql IMMUTABLE AS $$ SELECT 1 $$;
        CREATE TABLE public.entries (state shared_state);
        CREATE TABLE audit.entries (id bigint);";
    let facts = extract_migration_facts(migration);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let result = super::supplement_from_value(
        &state,
        None,
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "entries": {
                    "columns": { "state": { "dataType": "shared_state", "nullable": true, "ordinalPosition": 1 } },
                    "rowSecurity": { "enabled": false, "forced": false, "policies": {} },
                    "indexes": {}
                }
            },
            "functions": {
                "use_shared_state(shared_state)": {
                    "definition": "CREATE OR REPLACE FUNCTION public.use_shared_state(state shared_state)\n RETURNS integer\n LANGUAGE sql\n IMMUTABLE\nAS $function$ SELECT 1 $function$",
                    "returnsSet": false
                }
            },
            "enums": { "shared_state": { "values": ["queued", "done"] } },
            "views": {}
        }),
    )
    .unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    assert_eq!(catalog.functions().count(), 1);
    assert_eq!(catalog.enums().count(), 1);
}

#[test]
fn observed_function_keys_with_argument_names_match_by_identity() {
    let state = object_replay_state();
    let result = super::supplement_from_value(
        &state,
        Some("public"),
        object_catalog_extra(
            serde_json::json!({
                "rank_job_state(state job_state)": {
                    "definition": "CREATE OR REPLACE FUNCTION public.rank_job_state(state job_state)\n RETURNS integer\n LANGUAGE sql\n IMMUTABLE\nAS $function$ SELECT 1 $function$",
                    "returnsSet": false
                }
            }),
            serde_json::json!({}),
            serde_json::json!({}),
        ),
    )
    .unwrap();
    assert!(
        !result
            .conflicts
            .iter()
            .any(|conflict| conflict.object.starts_with("function:")),
        "{:?}",
        result.conflicts
    );
}

#[test]
fn changed_enum_literal_casts_in_a_view_still_conflict() {
    let sql = "CREATE TYPE row_state_a AS ENUM ('queued');
        CREATE TYPE row_state_b AS ENUM ('queued');
        CREATE TABLE rows_tbl (id bigint, state row_state_a);
        CREATE VIEW open_rows AS SELECT id FROM rows_tbl WHERE state <> 'queued'::row_state_a;";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let result = super::supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "views": {
                "open_rows": {
                    "materialized": false,
                    "definition": " SELECT id FROM rows_tbl WHERE state <> 'queued'::row_state_b"
                }
            }
        }),
    )
    .unwrap();
    assert!(result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.open_rows" && conflict.field == "definition"
    }));
}
