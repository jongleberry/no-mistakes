use super::super::analyze_project_json_impl;
use super::{prepared_sql_relations, AnalyzeProjectOptions};
use serde_json::{json, Value};
use std::path::PathBuf;

fn root() -> PathBuf {
    super::sql_relations_tests::root()
}

#[test]
fn invalid_executor_options_are_rejected_before_any_file_is_read() {
    for (report, expected) in [
        (
            json!({
                "type": "sqlRelations",
                "files": ["missing.ts"],
                "executorNames": ["runSql"],
            }),
            "importSpecifier is required when executor options are set",
        ),
        (
            json!({
                "type": "sqlRelations",
                "files": ["missing.ts"],
                "importSpecifier": "@example/db",
                "executorNames": ["runSql"],
                "extraExecutorNames": ["otherSql"],
            }),
            "executorNames and extraExecutorNames cannot both be set; use extraExecutorNames to extend the defaults",
        ),
    ] {
        let options: AnalyzeProjectOptions = serde_json::from_value(json!({
            "root": root(),
            "reports": [report],
        }))
        .unwrap();
        let error = prepared_sql_relations(&options.reports[0], &options)
            .err()
            .unwrap();
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn executor_reports_match_standalone_and_share_one_parse_with_tag_reports() {
    let executors_root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/sql-relations/executors-fixture"),
    );
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&executors_root);
    let root = fixture.path().canonicalize().unwrap();
    let files = ["src/with-tags.ts", "src/direct.ts"];
    let exec_only = json!({
        "files": files,
        "importSpecifier": "@example/db",
    });
    let combined = json!({
        "files": files,
        "sqlTags": [{ "module": "@example/db", "name": "sql" }],
        "importSpecifier": "@example/db",
    });
    let standalone_result = |mut query: Value| -> Value {
        query["root"] = json!(root);
        serde_json::from_str(
            &crate::queries::sql_relations::sql_relations_json_impl(crate::options::test_json_arg(
                query.to_string(),
            ))
            .unwrap(),
        )
        .unwrap()
    };
    let expected_exec = standalone_result(exec_only.clone());
    let expected_combined = standalone_result(combined.clone());
    let mut exec_report = exec_only;
    exec_report["type"] = json!("sqlRelations");
    let mut combined_report = combined;
    combined_report["type"] = json!("sqlRelations");

    no_mistakes::ast::begin_parse_count(&root);
    let output = analyze_project_json_impl(crate::options::test_json_arg(
        json!({
            "root": root,
            "reports": [exec_report, combined_report],
        })
        .to_string(),
    ))
    .unwrap();
    let counts = no_mistakes::ast::finish_parse_count(&root);
    let output: Value = serde_json::from_str(&output).unwrap();

    assert_eq!(output["reports"][0]["result"], expected_exec);
    assert_eq!(output["reports"][1]["result"], expected_combined);
    for file in files {
        assert_eq!(
            counts.get(&root.join(file)),
            Some(&1),
            "{file}: {counts:#?}"
        );
    }
}

#[test]
fn logical_namespace_choices_and_handed_interpolations_match_standalone() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/sql-relations/executors-fixture"),
    );
    let cases = [
        json!({
            "type": "sqlRelations",
            "files": ["src/choices.ts"],
            "importSpecifier": "@example/db",
        }),
        json!({
            "type": "sqlRelations",
            "files": ["src/handed-builder.ts"],
            "sqlTags": [{ "module": "@example/db", "name": "sql" }],
            "importSpecifier": "@example/db",
        }),
    ];
    let expected: Vec<Value> = cases
        .iter()
        .map(|case| {
            let mut query = case.clone();
            query.as_object_mut().unwrap().remove("type");
            query["root"] = json!(root);
            serde_json::from_str(
                &crate::queries::sql_relations::sql_relations_json_impl(
                    crate::options::test_json_arg(query.to_string()),
                )
                .unwrap(),
            )
            .unwrap()
        })
        .collect();
    let batch: Value = serde_json::from_str(
        &analyze_project_json_impl(crate::options::test_json_arg(
            json!({ "root": root, "reports": cases }).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(batch["reports"][0]["result"], expected[0]);
    assert_eq!(batch["reports"][1]["result"], expected[1]);
    let choice_lines: Vec<u64> = expected[0]["unresolved"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["line"].as_u64().unwrap())
        .collect();
    assert_eq!(choice_lines, [14, 15, 17, 18, 19, 21, 30, 31, 33]);
    let handed_lines: Vec<u64> = expected[1]["unresolved"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["line"].as_u64().unwrap())
        .collect();
    assert_eq!(handed_lines, [7, 12, 30, 34, 39]);
}
