use super::{supplement_from_value, CatalogTreatment};
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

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

#[test]
fn cte_shadowing_keeps_physical_relation_drift_visible() {
    let sql = "CREATE TABLE items (id bigint);
        CREATE VIEW item_count AS WITH items AS (SELECT 1 AS id) SELECT id FROM public.items;";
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
                "item_count": {
                    "materialized": false,
                    "definition": " WITH items AS (SELECT 1 AS id) SELECT id FROM items"
                }
            }
        }),
    )
    .unwrap();
    assert!(result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.item_count" && conflict.field == "definition"
    }));
    let database = result.project(CatalogTreatment::Database).unwrap();
    assert_eq!(
        database.view_relation("item_count").unwrap().definition,
        " WITH items AS (SELECT 1 AS id) SELECT id FROM items"
    );
}

#[test]
fn enum_literal_cast_that_changes_expression_type_still_conflicts() {
    let sql = "CREATE TYPE row_state AS ENUM ('queued');
        CREATE VIEW type_probe AS SELECT pg_catalog.pg_typeof('queued'::row_state) AS literal_type;";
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
                "type_probe": {
                    "materialized": false,
                    "definition": " SELECT pg_typeof('queued') AS literal_type"
                }
            },
            "enums": { "row_state": { "values": ["queued"] } }
        }),
    )
    .unwrap();
    assert!(result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.type_probe" && conflict.field == "definition"
    }));
}

#[test]
fn comparison_evidence_matches_generated_enum_literal_casts() {
    let sql = "CREATE TYPE row_state AS ENUM ('queued');
        CREATE TABLE rows_tbl (id bigint, state row_state);
        CREATE VIEW open_rows AS SELECT id FROM rows_tbl AS state_rows WHERE state_rows.state <> 'queued';";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "formatVersion": 2,
            "coverage": "complete",
            "schema": "public",
            "tables": {
                "rows_tbl": {
                    "columns": {
                        "id": { "dataType": "bigint", "nullable": true, "ordinalPosition": 1 },
                        "state": { "dataType": "row_state", "nullable": true, "ordinalPosition": 2 }
                    },
                    "indexes": {}
                }
            },
            "views": {
                "open_rows": {
                    "materialized": false,
                    "definition": " SELECT id FROM rows_tbl AS state_rows WHERE state_rows.state <> 'queued'::row_state"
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
fn single_source_column_qualifier_spelling_matches() {
    let sql = "CREATE TABLE jobs (id bigint);
        CREATE VIEW job_ids AS SELECT jobs.id FROM jobs;";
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
                }
            }
        }),
    )
    .unwrap();
    assert!(
        !result.conflicts.iter().any(|conflict| {
            conflict.object == "view:public.job_ids" && conflict.field == "definition"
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

#[test]
fn unproven_view_output_shapes_keep_generated_enum_casts() {
    let sql = "CREATE TYPE row_state AS ENUM ('queued');
        CREATE TABLE rows_tbl (id bigint, state row_state);
        CREATE VIEW missing_column_probe AS SELECT id FROM rows_tbl WHERE rows_tbl.missing <> 'queued';
        CREATE VIEW missing_relation_probe AS SELECT id FROM rows_tbl WHERE public.missing.state <> 'queued';
        CREATE VIEW cte_source AS WITH x AS (SELECT state FROM rows_tbl) SELECT state FROM x;
        CREATE VIEW cte_probe AS SELECT state FROM cte_source WHERE state <> 'queued';
        CREATE VIEW union_source AS SELECT state FROM rows_tbl UNION ALL SELECT state FROM rows_tbl;
        CREATE VIEW union_probe AS SELECT state FROM union_source WHERE state <> 'queued';
        CREATE VIEW join_source AS SELECT a.state FROM rows_tbl a JOIN rows_tbl b ON b.id = a.id;
        CREATE VIEW join_probe AS SELECT state FROM join_source WHERE state <> 'queued';
        CREATE VIEW cross_source AS SELECT a.state FROM rows_tbl a, rows_tbl b;
        CREATE VIEW cross_probe AS SELECT state FROM cross_source WHERE state <> 'queued';
        CREATE VIEW derived_source AS SELECT state FROM (SELECT state FROM rows_tbl) x;
        CREATE VIEW derived_probe AS SELECT state FROM derived_source WHERE state <> 'queued';
        CREATE VIEW expression_source AS SELECT upper(state::text) AS state FROM rows_tbl;
        CREATE VIEW expression_probe AS SELECT state FROM expression_source WHERE state <> 'queued';
        CREATE VIEW cycle_a AS SELECT state FROM cycle_b;
        CREATE VIEW cycle_b AS SELECT state FROM cycle_a;
        CREATE VIEW cycle_probe AS SELECT state FROM cycle_a WHERE state <> 'queued';";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("objects.sql", &facts)]);
    let view = |name: &str, definition: &str| {
        (
            name.to_string(),
            serde_json::json!({"materialized": false, "definition": definition}),
        )
    };
    let views = serde_json::Map::from_iter([
        view(
            "missing_column_probe",
            " SELECT id FROM rows_tbl WHERE rows_tbl.missing <> 'queued'::row_state",
        ),
        view(
            "missing_relation_probe",
            " SELECT id FROM rows_tbl WHERE public.missing.state <> 'queued'::row_state",
        ),
        view(
            "cte_probe",
            " SELECT state FROM cte_source WHERE state <> 'queued'::row_state",
        ),
        view(
            "union_probe",
            " SELECT state FROM union_source WHERE state <> 'queued'::row_state",
        ),
        view(
            "join_probe",
            " SELECT state FROM join_source WHERE state <> 'queued'::row_state",
        ),
        view(
            "cross_probe",
            " SELECT state FROM cross_source WHERE state <> 'queued'::row_state",
        ),
        view(
            "derived_probe",
            " SELECT state FROM derived_source WHERE state <> 'queued'::row_state",
        ),
        view(
            "expression_probe",
            " SELECT state FROM expression_source WHERE state <> 'queued'::row_state",
        ),
        view(
            "cycle_probe",
            " SELECT state FROM cycle_a WHERE state <> 'queued'::row_state",
        ),
    ]);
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
    for probe in [
        "missing_column_probe",
        "missing_relation_probe",
        "cte_probe",
        "union_probe",
        "join_probe",
        "cross_probe",
        "derived_probe",
        "expression_probe",
        "cycle_probe",
    ] {
        let object = format!("view:public.{probe}");
        assert!(
            result
                .conflicts
                .iter()
                .any(|conflict| conflict.object == object && conflict.field == "definition"),
            "{probe}: {:?}",
            result.conflicts
        );
    }
}

#[test]
fn enum_evidence_keeps_outer_scope_bindings_before_qualifier_normalization() {
    let sql = "CREATE TYPE job_state AS ENUM ('queued');
        CREATE TABLE jobs (id bigint, state job_state);
        CREATE TABLE archived_jobs (id bigint, state job_state);
        CREATE VIEW open_jobs AS SELECT id FROM jobs WHERE jobs.state = 'queued' AND EXISTS (SELECT 1 FROM archived_jobs);";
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
                "open_jobs": {
                    "materialized": false,
                    "definition": " SELECT id FROM jobs WHERE jobs.state = 'queued'::job_state AND EXISTS (SELECT 1 FROM archived_jobs)"
                }
            },
            "enums": { "job_state": { "values": ["queued"] } }
        }),
    )
    .unwrap();
    assert!(
        !result.conflicts.iter().any(|conflict| {
            conflict.object == "view:public.open_jobs" && conflict.field == "definition"
        }),
        "{:?}",
        result.conflicts
    );
}
