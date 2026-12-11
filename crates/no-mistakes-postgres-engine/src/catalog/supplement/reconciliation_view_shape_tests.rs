use super::supplement_from_value;
use crate::SchemaState;
use no_mistakes_postgres_sql::extract_migration_facts;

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
    assert!(!result.conflicts.iter().any(|conflict| {
        conflict.object == "view:public.cte_probe" && conflict.field == "definition"
    }));
    for probe in [
        "missing_column_probe",
        "missing_relation_probe",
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
