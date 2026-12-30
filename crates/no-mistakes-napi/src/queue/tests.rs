use crate::analyze_project::analyze_project_json_impl;
use serde_json::{json, Value};
use std::path::PathBuf;

#[test]
fn queue_queries_report_bad_sources_without_losing_valid_edges() {
    let cases = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/queue-ast-hop");
    for case in ["unread-source", "basic"] {
        let root = cases.join(case).join("fixture");
        let options = |value: Value| crate::options::test_json_arg(value.to_string());
        let check = crate::queue_check_json_impl(options(json!({
            "root": root, "includeDiagnostics": true
        })))
        .unwrap();
        let check: Value = serde_json::from_str(&check).unwrap();
        assert_eq!(check["findings"], json!([]));
        if case == "basic" {
            assert_eq!(check["diagnostics"], json!([]));
        } else {
            let warnings = check["diagnostics"].as_array().unwrap();
            assert_eq!(warnings.len(), 1);
            assert_eq!(warnings[0]["file"], "bad.ts");
            assert_eq!(warnings[0]["line"], 1);
            assert!(warnings[0]["message"]
                .as_str()
                .unwrap()
                .contains("syntax error"));
        }
        for indexed in [true, false] {
            let mut reports = vec![
                json!({"type":"queueCheck","includeDiagnostics":true}),
                json!({"type":"queues"}),
                json!({"type":"queueCheck"}),
            ];
            if indexed {
                reports.push(json!({"type":"queueEdges"}));
                let file = if case == "basic" {
                    "enqueue.ts"
                } else {
                    "bad.ts"
                };
                reports.push(json!({"type":"queueRelated","files":[file]}));
            }
            let result =
                analyze_project_json_impl(options(json!({"root":root,"reports":reports}))).unwrap();
            let batch: Value = serde_json::from_str(&result).unwrap();
            let rows = &batch["reports"];
            assert_eq!(rows[0]["result"], check);
            assert_eq!(rows[1]["result"]["diagnostics"], check["diagnostics"]);
            assert_eq!(rows[2]["result"], json!([]));
            if indexed {
                assert_eq!(rows[3]["result"].as_array().unwrap().len(), 2);
                assert_eq!(rows[4]["result"] == json!([]), case == "unread-source");
            }
        }
    }
}

#[test]
fn queue_queries_agree_on_imports_from_broken_or_excluded_files() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    for fixture in [
        "fixtures/check/queue-unread-files/imported-values",
        "fixtures/check/queue-unread-files/with-globs-imports",
        "test-cases/codebase-analysis/queue-skipped-processors/fixture",
    ] {
        let root = repo.join(fixture);
        let standalone = crate::queues_json_impl(json!({"root":root})).unwrap();
        let standalone: Value = serde_json::from_str(&standalone).unwrap();
        let batch = analyze_project_json_impl(json!({
            "root":root, "reports":[{"type":"queues"}]
        }))
        .unwrap();
        let batch: Value = serde_json::from_str(&batch).unwrap();
        assert_eq!(batch["reports"][0]["result"], standalone, "{fixture}");
        assert!(standalone["check"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| { row["kind"] != "single-flight-ordering" }));
        assert!(standalone["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| { row["file"] != "email/processors.ts" }));
    }
}

#[test]
fn symfony_gap_returns_diagnostics_by_default() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-queues-lang/symfony-opaque-handler");
    let check = crate::queue_check_json_impl(json!({"root":root})).unwrap();
    let check: Value = serde_json::from_str(&check).unwrap();
    assert_eq!(check["findings"], json!([]));
    assert!(check["diagnostics"][0]["message"]
        .as_str()
        .unwrap()
        .contains("unmatched-producer"));
    let batch =
        analyze_project_json_impl(json!({"root":root,"reports":[{"type":"queueCheck"}]})).unwrap();
    let batch: Value = serde_json::from_str(&batch).unwrap();
    assert_eq!(batch["reports"][0]["result"], check);
}
