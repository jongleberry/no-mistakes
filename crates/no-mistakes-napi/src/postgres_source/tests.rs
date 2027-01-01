use super::extract_executed_postgres_sql_json_impl;
use super::parse_postgres_sql_json_impl;
use super::postgres_idempotent_insert_json_impl;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

mod part1;
mod part2;
mod part3;
mod require_matches;

mod undeclared;

mod executor_names;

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

mod sql_outputs {
    use super::{extract_executed_postgres_sql_json_impl, json, Value};

    fn extract(request: Value) -> Value {
        serde_json::from_str(&extract_executed_postgres_sql_json_impl(request).unwrap()).unwrap()
    }

    fn conditional_outputs(source: &str) -> Vec<Value> {
        let request = json!({
            "sources":[{"fileName":"tiles.ts","source":source}],
            "importSpecifier":"db",
            "trustedSqlTags":[{"module":"sql-template-strings","name":"default"}],
        });
        let statements = extract(request.clone());
        let mut with_outputs = request;
        with_outputs["sqlOutputs"] = json!({});
        let report = extract(with_outputs);
        assert_eq!(report["statements"], statements);
        report["sqlOutputs"].as_array().unwrap().clone()
    }

    #[test]
    fn sql_outputs_identify_opposite_boolean_append_conditions() {
        let source = include_str!("../../../../fixtures/node-api/sql-outputs/polarity.ts");
        let rows = conditional_outputs(source);
        assert_eq!(rows.len(), 4);
        for ((offset, _), pair) in source.match_indices("flag:").zip(rows.as_chunks::<2>().0) {
            let inverted = offset == source.rfind("flag:").unwrap();
            for (row, filtered) in pair.iter().zip([false, true]) {
                let suffix = if filtered { " WHERE visible" } else { "" };
                assert_eq!(row["sqlText"], format!("SELECT * FROM tiles{suffix}"));
                assert_eq!(
                    row["condition"],
                    json!({
                        "parameter":"flag", "declarationStart":offset, "value":filtered != inverted
                    })
                );
                assert_eq!(row["complete"], false);
                assert_eq!(row["incompleteReason"], "unresolved-sql-fragment");
            }
        }
    }

    #[test]
    fn sql_outputs_preserve_else_and_tail_without_guessing_other_guards() {
        let source = include_str!("../../../../fixtures/node-api/sql-outputs/guards.ts");
        let rows = conditional_outputs(source);
        for (row, predicate, value) in [(&rows[0], "pale", true), (&rows[1], "visible", false)] {
            assert_eq!(
                row["sqlText"],
                format!("SELECT * FROM either_tiles WHERE {predicate} ORDER BY tint")
            );
            assert_eq!(
                row["condition"],
                json!({
                    "parameter":"flag", "declarationStart":source.find("flag:").unwrap(), "value":value
                })
            );
        }
        for (start, _) in source.match_indices("read(q)").skip(1) {
            let variants: Vec<_> = rows.iter().filter(|row| row["start"] == start).collect();
            assert!(!variants.is_empty(), "missing execution at {start}");
            assert!(
                variants.iter().all(|row| row.get("condition").is_none()),
                "{variants:?}"
            );
        }
    }

    #[test]
    fn sql_outputs_keep_executor_defaults_and_track_only_contributors() {
        let source = include_str!("../../../../fixtures/node-api/sql-outputs/source.ts");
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
        let source = include_str!("../../../../fixtures/node-api/sql-outputs/imports.js");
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

    #[test]
    fn sql_outputs_capture_sequence_results_at_the_original_sink_spans() {
        let source = include_str!("../../../../fixtures/node-api/sql-outputs/order.ts");
        let a = json!({"module":"lib","name":"a"});
        let b = json!({"module":"lib","name":"b"});
        let report = extract(json!({
            "sources":[{"fileName":"order.ts","source":source}],
            "importSpecifier":"db", "executorNames":["run"],
            "trustedSqlTags":[{"module":"db","name":"tag"}],
            "sqlOutputs":{"helpers":[a,b]}
        }));
        let rows = report["sqlOutputs"].as_array().unwrap();
        let expected = [
            ("(q.append(h()), q)", json!([a])),
            ("(r.append(h()), r)", json!([a])),
            ("(q.append(h()), q)", json!([a])),
            ("b(h())", json!([a, b])),
            ("q", json!([a])),
            ("(q = t`SELECT 8`, q.append(h()), q)", json!([a])),
        ];
        assert_eq!(rows.len(), expected.len() + 1);
        for (row, (expression, helpers)) in rows.iter().zip(expected) {
            let start = row["start"].as_u64().unwrap() as usize;
            let end = row["end"].as_u64().unwrap() as usize;
            assert_eq!(&source[start..end], expression);
            assert_eq!(row["helpers"], helpers, "{expression}");
            assert_eq!(row["complete"], false, "{expression}");
        }
        assert_eq!(rows[5]["sqlText"], "SELECT 8");
    }

    #[test]
    fn sql_outputs_join_paths_and_trace_executor_holes_and_live_builders() {
        let source = include_str!("../../../../fixtures/node-api/sql-outputs/review.ts");
        let a = json!({"module":"lib","name":"a"});
        let b = json!({"module":"lib","name":"b"});
        let mut request = json!({
            "sources":[{"fileName":"review.ts","source":source}],
            "importSpecifier":"db", "executorNames":["run"],
            "executorSyntax":{"taggedTemplates":true},
            "trustedSqlTags":[{"module":"db","name":"tag"}]
        });
        let defaults = extract(request.clone());
        request["sqlOutputs"] = json!({"helpers":[a,b]});
        let report = extract(request.clone());
        assert_eq!(report["statements"], defaults);
        let rows = report["sqlOutputs"].as_array().unwrap();
        let expected = [
            (5, "a"),
            (6, "a"),
            (7, ""),
            (8, "a"),
            (9, "a"),
            (10, "a"),
            (12, ""),
            (13, "a"),
            (14, "a"),
            (15, "ab"),
            (16, "ab"),
            (17, "ab"),
            (18, "a"),
            (19, "ab"),
            (20, "ab"),
            (21, "ab"),
            (22, "a"),
            (22, "a"),
            (23, "ab"),
            (24, "a"),
            (26, "b"),
            (27, "b"),
            (28, "ab"),
            (29, "b"),
            (29, "a"),
            (30, "a"),
            (30, ""),
            (31, ""),
            (33, "b"),
            (35, ""),
            (37, "a"),
            (38, "ab"),
            (39, "a"),
            (40, "b"),
            (41, "a"),
            (42, "a"),
            (43, ""),
            (45, "a"),
        ];
        assert_eq!(rows.len(), expected.len());
        for (row, (line, helpers)) in rows.iter().zip(expected) {
            let start = row["start"].as_u64().unwrap() as usize;
            let end = row["end"].as_u64().unwrap() as usize;
            assert_eq!(source[..start].matches('\n').count() + 1, line);
            let kind = match line {
                8 | 35 => "executed",
                10 | 33 | 45 => "exported",
                23 => "pushed",
                _ => "returned",
            };
            assert_eq!(row["kind"], kind, "line {line}");
            let imports = match helpers {
                "a" => json!([a]),
                "b" => json!([b]),
                "ab" => json!([a, b]),
                _ => json!([]),
            };
            assert_eq!(row["helpers"], imports, "line {line}");
            if !matches!(line, 7 | 30) {
                assert_eq!(row["complete"], matches!(line, 31 | 35), "line {line}");
            }
            if row["complete"] == false {
                assert!(row["incompleteReason"].is_string());
            }
            match line {
                5 | 6 | 12 => assert!(row["sqlText"].is_null()),
                7 => assert_eq!(row["sqlText"], "SELECT 3"),
                8 => {
                    assert_eq!(&source[start..end], "run`SELECT 4 ${h()}`");
                    assert_eq!(row["sqlText"], "SELECT 4 $1");
                }
                45 => assert_eq!(row["sqlText"], "SELECT 20"),
                _ => {}
            }
        }
        request["executorSyntax"]["taggedTemplates"] = json!(false);
        let calls = extract(request);
        let executed = calls["sqlOutputs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["kind"] == "executed")
            .unwrap();
        assert_eq!(executed["sqlText"], "SELECT 16");
        assert_eq!(executed["complete"], true);
        assert_eq!(executed["helpers"], json!([]));
    }
}
