use super::{extract_executed_postgres_sql_json_impl, json, Value};

fn extract(request: Value) -> Value {
    serde_json::from_str(&extract_executed_postgres_sql_json_impl(request).unwrap()).unwrap()
}

#[test]
fn sql_outputs_keep_executor_defaults_and_track_only_contributors() {
    let source = include_str!("../../../../../fixtures/node-api/sql-outputs/source.ts");
    let helper = json!({"module":"lib","name":"a"});
    for resolve in [false, true] {
        let mut request = json!({
            "sources":[{"fileName":"source.ts","source":source}],
            "importSpecifier":"db", "executorNames":["run"],
            "trustedSqlTags":[{"module":"db","name":"tag"}],
            "resolveImports":resolve
        });
        let defaults = extract(request.clone());
        assert_eq!(defaults.as_array().unwrap().len(), 1);
        assert_eq!(defaults[0]["line"], 7);
        assert_eq!(defaults[0]["complete"], false);
        request["includeDiagnostics"] = json!(true);
        let diagnostics = extract(request.clone());
        assert!(diagnostics.get("sqlOutputs").is_none());
        request["sqlOutputs"] = json!({"helpers":[helper]});
        let mut report = extract(request);
        let outputs = report
            .as_object_mut()
            .unwrap()
            .remove("sqlOutputs")
            .unwrap();
        assert_eq!(report, diagnostics);
        assert_eq!(report["statements"], defaults);
        let rows = outputs.as_array().unwrap();
        for (row, (kind, expression, contributed)) in rows.iter().zip([
            ("returned", "h()", true),
            ("returned", "t`SELECT 1`", false),
            ("returned", "q", true),
            ("executed", "run(q)", true),
            ("exported", "t`SELECT 4`", false),
            ("exported", "t`SELECT 5`", false),
            (
                "returned",
                "t`SELECT 6`.append(h()).append(t` LIMIT 1`)",
                true,
            ),
            ("pushed", "h()", true),
            ("pushed", "t`SELECT 7`", false),
            ("returned", "x", false),
            ("returned", "q", false),
            ("returned", "t`SELECT ${x}`", true),
            ("returned", "q", true),
            ("exported", "fragment", true),
            ("returned", "q", false),
            ("returned", "q.append(h())", true),
            ("returned", "q", false),
            ("returned", "q", false),
        ]) {
            let start = row["start"].as_u64().unwrap() as usize;
            let end = row["end"].as_u64().unwrap() as usize;
            assert_eq!(&source[start..end], expression);
            assert_eq!(row["kind"], kind);
            assert_eq!(
                row["helpers"],
                if contributed {
                    json!([helper])
                } else {
                    json!([])
                }
            );
            if contributed {
                assert_eq!(row["complete"], false);
                assert!(row["incompleteReason"].is_string());
            }
        }
        assert_eq!(rows.len(), 18);
        assert_eq!(rows[14]["sqlText"], "SELECT 12");
        assert_eq!(rows[16]["complete"], false);
        assert_eq!(rows[17]["sqlText"], "SELECT 16 + 1");
        assert_eq!(rows[17]["complete"], true);
        assert_eq!(rows[1]["sqlText"], "SELECT 1");
        assert_eq!(rows[1]["complete"], true);
        assert_eq!(rows[10]["complete"], false);
    }
}

#[test]
fn sql_outputs_validate_before_analysis() {
    for (option, message) in [
        (json!(null), "sqlOutputs must be an object"),
        (
            json!({"helpers":[{"module":" ","name":"x"}]}),
            "nonempty module and name",
        ),
        (
            json!({"helpers":[{"module":"x","name":""}]}),
            "nonempty module and name",
        ),
        (json!({"other":true}), "unknown field"),
    ] {
        let error = extract_executed_postgres_sql_json_impl(json!({
            "sources":[], "importSpecifier":"db", "sqlOutputs":option
        }))
        .unwrap_err();
        assert!(error.to_string().contains(message), "{error}");
    }
}

#[test]
fn sql_outputs_use_module_identity_and_utf8_bytes_without_executors() {
    let source = include_str!("../../../../../fixtures/node-api/sql-outputs/imports.js");
    let mut request = json!({
        "sources":[{"fileName":"imports.js","source":source}],
        "importSpecifier":"db",
        "trustedSqlTags":[{"module":"db","name":"tag"}]
    });
    assert_eq!(extract(request.clone()), json!([]));
    request["sqlOutputs"] = json!({});
    let tags = extract(request.clone());
    assert_eq!(tags["sqlOutputs"].as_array().unwrap().len(), 3);
    let helper = json!({"module":"lib","name":"default"});
    request["sqlOutputs"] = json!({"helpers":[helper,{"module":"lib","name":"a"}]});
    let report = extract(request);
    let rows = report["sqlOutputs"].as_array().unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0]["start"], source.find("tag`SELECT").unwrap());
    assert_eq!(rows[1]["helpers"], json!([helper]));
    assert_eq!(rows[1]["sqlText"], Value::Null);
    assert_eq!(rows[2]["helpers"], json!([]));
    assert_eq!(rows[3]["complete"], false);
    assert_eq!(rows[3]["incompleteReason"], "unresolved-sql-fragment");
}
