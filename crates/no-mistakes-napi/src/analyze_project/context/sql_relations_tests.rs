use super::super::analyze_project_json_impl;
use super::{prepared_sql_relations, AnalyzeProjectOptions};
use serde_json::{json, Value};
use std::path::PathBuf;

fn query() -> Value {
    json!({
        "files": ["src/matching.ts", "src/appends.ts", "missing.ts"],
        "sqlTags": [{ "module": "@example/db", "name": "sql" }],
        "relations": ["public.items"],
    })
}

fn root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/napi/analyze-project-sql-relations/project"),
    )
}

fn standalone() -> Value {
    let mut options = query();
    options["root"] = json!(root());
    serde_json::from_str(
        &crate::queries::sql_relations::sql_relations_json_impl(crate::options::test_json_arg(
            options.to_string(),
        ))
        .unwrap(),
    )
    .unwrap()
}

#[test]
fn the_report_matches_the_standalone_query_alone_and_in_a_batch() {
    let expected = standalone();
    assert_eq!(expected["relations"][0]["relation"], "items");
    assert_eq!(expected["unresolved"][0]["file"], "missing.ts");
    let mut report = query();
    report["type"] = json!("sqlRelations");
    for others in [
        vec![],
        vec![json!({ "type": "dependencies", "files": ["src/matching.ts"] })],
    ] {
        let mut reports = vec![report.clone()];
        reports.extend(others.clone());
        let output = analyze_project_json_impl(crate::options::test_json_arg(
            json!({ "root": root(), "reports": reports }).to_string(),
        ))
        .unwrap();
        let output: Value = serde_json::from_str(&output).unwrap();
        assert_eq!(
            output["reports"][0]["result"], expected,
            "beside {others:?}"
        );
    }
}

#[test]
fn a_report_without_a_tag_is_rejected_before_any_file_is_read() {
    let options: AnalyzeProjectOptions = serde_json::from_value(json!({
        "root": root(),
        "reports": [{ "type": "sqlRelations", "files": ["missing.ts"] }],
    }))
    .unwrap();

    let error = prepared_sql_relations(&options.reports[0], &options)
        .err()
        .unwrap();

    assert_eq!(error.to_string(), "sqlTags must contain at least one tag");
}
