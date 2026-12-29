use serde_json::{json, Value};
use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop/file-scope/fixture")
        .canonicalize()
        .unwrap()
}

/// One call, one configuration: the plans keep the producer outside `enqueues`,
/// and the traversals between them leave it out.
#[test]
fn a_batch_narrows_queue_edges_for_traversals_and_not_for_plans() {
    let worker = "jobs/src/processors.mts";
    let traversal = |report: &str, file: &str| json!({ "type": report, "files": [file] });
    let output = crate::analyze_project::analyze_project_value_impl(json!({
        "root": fixture(),
        "reports": [
            traversal("dependents", worker),
            { "type": "testsPlan", "fullSuiteThreshold": "off", "framework": "vitest", "changedFiles": [worker] },
            traversal("dependencies", "api/scripts/backfill.ts"),
            { "type": "testsImpact", "entrypoints": [worker] },
            traversal("dependents", worker),
            { "type": "queueEdges" },
        ]
    }))
    .unwrap();
    let output: Value = serde_json::from_str(&output).unwrap();
    let results: Vec<_> = output["reports"].as_array().unwrap().iter().collect();

    for index in [0, 4] {
        let dependents = results[index]["result"].to_string();
        assert!(dependents.contains("api/src/send.test.ts"), "{dependents}");
        assert!(!dependents.contains("backfill"), "{dependents}");
    }
    for index in [1, 3] {
        let tests = results[index]["result"]["selected_tests"].as_array();
        let tests: Vec<_> = tests.unwrap().iter().map(|t| &t["test_file"]).collect();
        assert_eq!(
            tests,
            ["api/scripts/backfill.test.ts", "api/src/send.test.ts"]
        );
    }
    let dependencies = results[2]["result"].to_string();
    assert!(dependencies.contains("api/src/queues.ts"), "{dependencies}");
    assert!(!dependencies.contains(worker), "{dependencies}");
    let edges = results[5]["result"].to_string();
    assert!(edges.contains("api/src/send.ts"), "{edges}");
    assert!(!edges.contains("backfill"), "{edges}");
}

#[test]
fn queue_apis_apply_the_project_file_scope() {
    let root = fixture();
    let options = || crate::options::test_json_arg(json!({ "root": root }).to_string());
    let parse = |text: String| serde_json::from_str::<Value>(&text).unwrap();
    let edges = parse(super::queue_edges_json_impl(options()).unwrap());
    let check = parse(super::queue_check_json_impl(options()).unwrap());
    let report = parse(super::queues_json_impl(options()).unwrap());

    let ends: Vec<_> = edges
        .as_array()
        .unwrap()
        .iter()
        .map(|edge| json!([edge["from"], edge["to"]]))
        .collect();
    assert_eq!(
        ends,
        [
            json!(["api/src/queues.ts#ship", "jobs/src/worker.ts"]),
            json!(["api/src/send.ts", "api/src/queues.ts#ship"]),
        ]
    );
    let files: Vec<_> = check
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["file"].clone())
        .collect();
    assert_eq!(
        files,
        [json!("api/src/send.ts"), json!("jobs/src/worker.ts")]
    );
    let listed = |side: &str| -> std::collections::BTreeSet<String> {
        let sites = report[side].as_array().unwrap().iter();
        sites
            .map(|site| site["file"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        listed("producers").into_iter().collect::<Vec<_>>(),
        ["api/src/refund.ts", "api/src/send.ts"]
    );
    assert_eq!(
        listed("workers").into_iter().collect::<Vec<_>>(),
        ["jobs/src/worker.ts"]
    );
}
