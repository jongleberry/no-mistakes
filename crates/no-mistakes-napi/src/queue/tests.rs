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
