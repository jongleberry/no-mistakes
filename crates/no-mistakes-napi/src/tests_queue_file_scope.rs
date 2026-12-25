use serde_json::{json, Value};
use std::path::PathBuf;

#[test]
fn queue_apis_apply_the_project_file_scope() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop/file-scope/fixture")
        .canonicalize()
        .unwrap();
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
