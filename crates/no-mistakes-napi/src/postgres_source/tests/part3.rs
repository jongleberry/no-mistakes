use super::super::postgres_require_matches_json_impl;
use super::*;

#[test]
fn native_conflict_expression_binding_retains_targets_and_diagnostics() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/insert-conflict-expressions.sql"
    ));
    let facts: serde_json::Value = serde_json::from_str(
        &parse_postgres_sql_json_impl(serde_json::json!({ "sql": sql })).unwrap(),
    )
    .unwrap();
    assert_eq!(facts["diagnostics"], serde_json::json!([]));
    assert_eq!(facts["statements"].as_array().unwrap().len(), 5);
    assert_eq!(
        facts["statements"][0]["insert"]["onConflict"]["action"]["assignments"][0]["target"]
            ["subscripts"][0]["sql"],
        "values[1]"
    );
    assert_eq!(
        facts["statements"][1]["insert"]["onConflict"]["target"]["kind"],
        "expressions"
    );
    assert_eq!(
        facts["statements"][2]["insert"]["onConflict"]["action"]["assignments"][0]["target"]
            ["subscripts"][0]["sql"],
        "1"
    );
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/insert-conflict-expressions-invalid.sql"
    ));
    let facts: serde_json::Value = serde_json::from_str(
        &parse_postgres_sql_json_impl(serde_json::json!({ "sql": sql })).unwrap(),
    )
    .unwrap();
    assert_eq!(facts["diagnostics"].as_array().unwrap().len(), 15);
    assert_eq!(facts["statements"].as_array().unwrap().len(), 15);
}

#[test]
fn native_conflict_indirection_and_operator_classes_keep_enclosing_inserts() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/insert-conflict-indirection.sql"
    ));
    let result: serde_json::Value = serde_json::from_str(
        &parse_postgres_sql_json_impl(serde_json::json!({ "sql": sql })).unwrap(),
    )
    .unwrap();
    assert_eq!(result["diagnostics"], serde_json::json!([]));
    assert_eq!(result["statements"].as_array().unwrap().len(), 5);
    assert_eq!(
        result["statements"][1]["insert"]["onConflict"]["action"]["assignments"][0]["target"]
            ["indirection"][1]["kind"],
        "field"
    );
    assert_eq!(
        result["statements"][2]["insert"]["onConflict"]["target"]["operatorClasses"][0]["name"]
            ["sql"],
        "text_pattern_ops"
    );
}

#[test]
fn opaque_array_callbacks_keep_both_sql_proof_flags_false() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/executed-source/control-flow-array-callbacks.ts"
    ));
    let result: serde_json::Value = serde_json::from_str(
        &extract_executed_postgres_sql_json_impl(serde_json::json!({
            "sources": [{"fileName":"control-flow-array-callbacks.ts", "source":source}],
            "importSpecifier":"@example/db", "resolveImports":true,
            "trustedSqlTags":[{"module":"@example/db", "name":"sql"}]
        }))
        .unwrap(),
    )
    .unwrap();
    let rows = result.as_array().unwrap();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["complete"], false);
    assert_eq!(rows[0]["onlyValuePlaceholders"], false);
    assert!(rows[0]["sqlText"].is_null(), "{rows:?}");
    assert_eq!(rows[0]["incompleteReason"], "unresolved-value-or-effect");
}

#[test]
fn executed_source_conditional_executor_bindings_are_lexical() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/executed-source/conditional-executors.ts"
    ));
    for resolve_imports in [false, true] {
        let result: serde_json::Value = serde_json::from_str(
            &extract_executed_postgres_sql_json_impl(serde_json::json!({
                "sources": [{"fileName": "conditional-executors.ts", "source": source}],
                "importSpecifier": "@example/db",
                "executorNames": ["read", "write"],
                "resolveImports": resolve_imports
            }))
            .unwrap(),
        )
        .unwrap();
        let facts = result.as_array().unwrap();
        let annotations: Vec<_> = facts
            .iter()
            .map(|fact| fact["annotation"].as_str().unwrap())
            .collect();
        assert_eq!(
            annotations,
            [
                "assigned",
                "direct",
                "nested",
                "outer",
                "deep",
                "outside-class"
            ],
            "resolveImports={resolve_imports}: {result}"
        );
        for fact in facts {
            assert_eq!(fact["fileName"], "conditional-executors.ts");
            assert_eq!(fact["complete"], true, "{fact}");
            assert!(fact["sqlText"]
                .as_str()
                .unwrap()
                .contains("SELECT id FROM items"));
            let line = fact["line"].as_u64().unwrap() as usize;
            assert!(source
                .lines()
                .nth(line - 1)
                .unwrap()
                .contains(fact["annotation"].as_str().unwrap()));
        }
    }
}

#[test]
fn source_inventory_keeps_duplicate_declarations_and_excludes_generated_ddl() {
    let sql = include_str!("../../../../../fixtures/postgres-facts/source/table-inventory.sql");
    let output = super::super::postgres_table_inventory_json_impl(json!([
        {"fileName":"changes.sql", "sql":sql},
        {"sql":""}
    ]))
    .unwrap();
    let files: Value = serde_json::from_str(&output).unwrap();
    let tables = files[0]["tables"].as_array().unwrap();
    assert_eq!(tables.len(), 2, "{files}");
    assert_eq!(tables[0]["columns"][0]["name"]["identity"], "weight");
    assert_eq!(tables[1]["columns"][0]["name"]["identity"], "label");
    assert_eq!(files[1]["tables"], json!([]));
}

#[test]
fn supplied_match_variants_keep_partial_diagnostics_and_counts() {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/napi/postgres-require-matches");
    let mut request = read_json(&dir.join("matches.json"));
    request["inputs"].as_array_mut().unwrap().extend(
        read_json(&dir.join("more.json"))
            .as_array()
            .unwrap()
            .iter()
            .cloned(),
    );
    let _: napi::bindgen_prelude::AsyncTask<crate::async_task::PureJsonTask> =
        crate::postgres_source::postgres_require_matches_json(
            serde_json::to_vec(&request).unwrap().into(),
        );
    let reports: Vec<Value> =
        serde_json::from_str(&postgres_require_matches_json_impl(request.clone()).unwrap())
            .unwrap();
    assert_eq!(reports.len(), 12);
    for (input, report) in request["inputs"].as_array().unwrap().iter().zip(&reports) {
        assert_eq!(report["fileName"], input["fileName"]);
    }
    assert_eq!(reports[0]["status"], "valid");
    assert_eq!(reports[1]["status"], "noProtectedReads");
    assert_eq!(reports[2]["violations"][0]["line"], 1);
    assert_eq!(reports[3]["incompleteReasons"], json!(["unproven-match"]));
    assert_eq!(reports[4]["matchedReads"], 2);
    assert_eq!(reports[8]["status"], "violation");
    assert_eq!(reports[8]["incompleteReasons"], json!(["parse-error"]));
    assert_eq!(reports[9]["status"], "incomplete");
    assert_eq!(
        reports[10]["incompleteReasons"],
        json!(["incomplete-query"])
    );
    assert_eq!(reports[11]["incompleteReasons"], json!(["no-statement"]));
    request["inputs"][0]["fileName"] = json!(" ");
    assert!(postgres_require_matches_json_impl(request)
        .unwrap_err()
        .reason
        .contains("fileName"));
}
