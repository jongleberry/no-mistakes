use super::super::analyze_project_json_impl;
use super::{prepared_sql_relations, AnalyzeProjectOptions};
use serde_json::{json, Value};
use std::path::PathBuf;

fn query() -> Value {
    json!({
        "files": [
            "src/matching.ts",
            "src/appends.ts",
            "src/broken.ts",
            "src/unterminated.ts",
            "notes.sql",
            "missing.ts",
        ],
        "sqlTags": [{ "module": "@example/db", "name": "sql" }],
        "relations": ["public.items"],
    })
}

pub(super) fn root() -> PathBuf {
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
fn a_split_statement_keeps_its_relation_beside_what_is_not_read() {
    let result = standalone();
    let row = |line: u32, key: &str, value: &str| {
        let mut row = json!({ "file": "src/appends.ts", "line": line });
        row[key] = json!(value);
        row
    };
    let mut relation = row(57, "relation", "items");
    relation["access"] = json!("read");
    let relations = result["relations"].as_array().unwrap();
    assert!(relations.contains(&relation), "{relations:#?}");
    let unresolved = result["unresolved"].as_array().unwrap();
    for (line, reason) in [
        (57, "unparsed-template"),
        (58, "unread-append"),
        (59, "unparsed-template"),
    ] {
        let gap = row(line, "reason", reason);
        assert!(unresolved.contains(&gap), "{gap} in {unresolved:#?}");
    }
}

#[test]
fn a_batch_parses_each_named_file_once() {
    // Its own copy, so that no other test's parses are counted.
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&root());
    let root = fixture.path().canonicalize().unwrap();
    let mut report = query();
    report["type"] = json!("sqlRelations");
    // A second tag list reads the same files.
    let mut other = report.clone();
    other["sqlTags"] = json!([{ "module": "@example/other", "name": "sql" }]);
    other["sqlConstants"] = json!([{ "module": "src/matching.ts", "name": "bare" }]);
    let named = [
        "src/matching.ts",
        "src/appends.ts",
        "src/broken.ts",
        "src/unterminated.ts",
    ];
    let dependencies = json!({ "type": "dependencies", "files": ["src/matching.ts"] });
    // `symbols` fails on a file it cannot parse.
    let symbols = json!({ "type": "symbols", "files": named[..2] });
    let literals = json!({ "type": "stringLiterals", "files": named });
    let check = json!({ "type": "check" });
    for others in [
        vec![other.clone()],
        vec![dependencies.clone()],
        vec![symbols],
        vec![literals],
        vec![check.clone()],
        vec![check, dependencies, other],
    ] {
        let mut reports = vec![report.clone()];
        reports.extend(others.clone());
        no_mistakes::ast::begin_parse_count(&root);
        let output = analyze_project_json_impl(crate::options::test_json_arg(
            json!({ "root": root, "reports": reports }).to_string(),
        ))
        .unwrap();
        let counts = no_mistakes::ast::finish_parse_count(&root);
        let output: Value = serde_json::from_str(&output).unwrap();

        assert_eq!(output["reports"][0]["result"], standalone(), "{others:?}");
        for file in named {
            assert_eq!(
                counts.get(&root.join(file)),
                Some(&1),
                "{file} beside {others:?}: {counts:#?}"
            );
        }
    }
}

#[test]
fn a_report_without_a_selector_is_rejected_before_any_file_is_read() {
    let options: AnalyzeProjectOptions = serde_json::from_value(json!({
        "root": root(),
        "reports": [{ "type": "sqlRelations", "files": ["missing.ts"] }],
    }))
    .unwrap();

    let error = prepared_sql_relations(&options.reports[0], &options)
        .err()
        .unwrap();

    assert_eq!(
        error.to_string(),
        "at least one of sqlTags, sqlConstants or importSpecifier is required"
    );
}

#[test]
fn append_contract_requires_the_import_identity_and_a_relation_position() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sql-relations/identifier");
    let tag = json!({"module":"sql-template-strings","name":"default"});
    let options = json!({
        "root":root, "files":["edges.mts","missing.mts","terminal.mts"], "sqlTags":[tag],
        "sqlIdentifierHelpers":[{"module":"./helpers.mts","name":"pick","argumentIndex":1}]
    });
    let report: Value = serde_json::from_str(
        &crate::queries::sql_relations::sql_relations_json_impl(options).unwrap(),
    )
    .unwrap();
    assert_eq!(
        report["dynamicRelations"],
        json!([
            {"file":"edges.mts","line":7,"access":"read","memberPath":"config.source"},
            {"file":"edges.mts","line":8,"access":"write","memberPath":"config.target"},
            {"file":"edges.mts","line":36,"access":"read","memberPath":"config.direct"},
            {"file":"terminal.mts","line":6,"access":"read","memberPath":"config.source"}
        ])
    );
    assert!(report["unresolved"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["file"] == "missing.mts"));
    let request = json!({
        "root":root.join("configured"), "reports":[{"type":"sqlRelations","files":["input.mts"],"sqlTags":[tag]}]
    });
    let batch: Value = serde_json::from_str(&analyze_project_json_impl(request).unwrap()).unwrap();
    assert_eq!(
        batch["reports"][0]["result"]["dynamicRelations"][0]["memberPath"],
        "config.source"
    );
}

#[test]
fn automatic_config_failure_keeps_sql_rows_and_explicit_config_fails() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sql-relations");
    for fixture in ["unknown-key", "invalid-yaml"] {
        let project = root.join(fixture);
        let mut request = json!({
            "root":project, "reports":[{"type":"sqlRelations","files":["query.ts"],
                "sqlTags":[{"module":"sql-template-strings","name":"default"}]}]
        });
        let batch: Value =
            serde_json::from_str(&analyze_project_json_impl(request.clone()).unwrap()).unwrap();
        let report = &batch["reports"][0]["result"];
        assert_eq!(report["relations"][0]["relation"], "inventory");
        assert_eq!(report["unresolved"][0]["reason"], "config-error");
        request["config"] = json!(project.join(".no-mistakes.yml"));
        assert!(analyze_project_json_impl(request).is_err());
    }
}
