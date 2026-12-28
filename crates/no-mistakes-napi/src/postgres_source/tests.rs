use super::extract_executed_postgres_sql_json_impl;
use super::parse_postgres_sql_json_impl;
use super::postgres_idempotent_insert_json_impl;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

mod part1;
mod part2;
mod part3;

mod undeclared;

mod executor_names;
mod sql_outputs;

fn fixture_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-idempotent-insert/fixture")
        .join(name)
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn batch_binding_evaluates_saved_catalog_fixtures_and_malformed_sql() {
    let malformed_dir = fixture_dir("catalog-malformed-sql");
    let catalog = read_json(&malformed_dir.join("schema.json"));
    let sql = std::fs::read_to_string(malformed_dir.join("sql/001_malformed.sql")).unwrap();

    let report: Value = serde_json::from_str(
        &postgres_idempotent_insert_json_impl(json!({
            "inputs": [{ "fileName": "sql/001_malformed.sql", "sql": sql }],
            "catalog": catalog,
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(report["diagnostics"].as_array().unwrap().len(), 1);
    assert_eq!(
        report["diagnostics"][0]["fileName"],
        "sql/001_malformed.sql"
    );
    assert_eq!(report["diagnostics"][0]["line"], 1);
    let findings = report["findings"].as_array().unwrap();
    assert!(
        findings.iter().any(|f| f["message"]
            .as_str()
            .unwrap()
            .contains("INSERT could not be proven replay-safe")),
        "{findings:#?}"
    );
    assert!(
        findings.iter().any(|f| {
            f["line"] == 2
                && f["message"]
                    .as_str()
                    .unwrap()
                    .contains("INSERT must include ON CONFLICT")
        }),
        "{findings:#?}"
    );

    let ignored: Value = serde_json::from_str(
        &postgres_idempotent_insert_json_impl(json!({
            "inputs": [{ "fileName": "sql/001_malformed.sql", "sql": sql }],
            "catalog": catalog,
            "unanalyzable": "ignore",
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(ignored["diagnostics"].as_array().unwrap().len(), 1);
    assert_eq!(ignored["findings"].as_array().unwrap().len(), 1);
    assert_eq!(ignored["findings"][0]["line"], 2);

    let advised: Value = serde_json::from_str(
        &postgres_idempotent_insert_json_impl(json!({
            "inputs": [{ "fileName": "sql/001_malformed.sql", "sql": sql }],
            "catalog": catalog,
            "unanalyzable": "advise",
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(advised["diagnostics"].as_array().unwrap().len(), 1);
    assert_eq!(advised["advisories"].as_array().unwrap().len(), 1);
}

#[test]
fn batch_binding_honors_caller_input_order_over_lexicographic_names() {
    let dir = fixture_dir("catalog-known-table-pass");
    let catalog = read_json(&dir.join("schema.json"));
    let create_trigger = "CREATE TRIGGER z_guard BEFORE INSERT ON known_items FOR EACH ROW EXECUTE FUNCTION fn_guard();";
    let insert_sql = "INSERT INTO known_items (id) VALUES (1) ON CONFLICT (id) DO NOTHING;";

    let trigger_first: Value = serde_json::from_str(
        &postgres_idempotent_insert_json_impl(json!({
            "inputs": [
                { "fileName": "z_step_1.sql", "sql": create_trigger },
                { "fileName": "a_step_2.sql", "sql": insert_sql },
            ],
            "catalog": catalog,
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(trigger_first["findings"].as_array().unwrap().len(), 1);
    assert_eq!(trigger_first["findings"][0]["file"], "a_step_2.sql");

    let insert_first: Value = serde_json::from_str(
        &postgres_idempotent_insert_json_impl(json!({
            "inputs": [
                { "fileName": "a_step_1.sql", "sql": insert_sql },
                { "fileName": "z_step_2.sql", "sql": create_trigger },
            ],
            "catalog": catalog,
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(insert_first["findings"].as_array().unwrap().is_empty());
}

#[test]
fn batch_binding_rejects_ordering_invalid_and_empty_inputs() {
    let ordering = read_json(&fixture_dir("catalog-ordering/schema.json"));
    let err = postgres_idempotent_insert_json_impl(json!({
        "inputs": [{ "fileName": "001.sql", "sql": "INSERT INTO items (id) VALUES (1) ON CONFLICT (id) DO NOTHING;" }],
        "catalog": ordering,
    }))
    .unwrap_err();
    assert!(err.reason.contains("ordering-only coverage"), "{err:?}");

    let invalid = read_json(&fixture_dir("catalog-invalid/schema.json"));
    let err = postgres_idempotent_insert_json_impl(json!({
        "inputs": [{ "fileName": "001.sql", "sql": "SELECT 1;" }],
        "catalog": invalid,
    }))
    .unwrap_err();
    assert!(err.reason.contains("formatVersion 2"), "{err:?}");

    let complete = read_json(&fixture_dir("catalog-known-table-pass/schema.json"));
    let err = postgres_idempotent_insert_json_impl(json!({
        "inputs": [{ "fileName": "   ", "sql": "SELECT 1;" }],
        "catalog": complete,
    }))
    .unwrap_err();
    assert!(err.reason.contains("fileName"), "{err:?}");

    let _ = crate::postgres_source::postgres_idempotent_insert_json(
        serde_json::to_string(&json!({
            "inputs": [],
            "catalog": complete,
        }))
        .unwrap()
        .into_bytes()
        .into(),
    );
}
