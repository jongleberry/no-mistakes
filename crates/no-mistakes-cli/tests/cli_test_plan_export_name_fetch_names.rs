use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn function_name(report: &Value, path: &str) -> Value {
    for route in report["routes"].as_array().unwrap() {
        for call in route["apiCalls"].as_array().unwrap() {
            if call["path"] == path {
                return call.get("functionName").cloned().unwrap_or(Value::Null);
            }
        }
    }
    panic!("missing {path} in {report}");
}

#[test]
fn fetches_keeps_the_enclosing_name_for_a_wrapped_callback() {
    // Helper ownership is off for `fetches`. A wrapped export stays unnamed,
    // and a callback inside `Page` stays `Page`.
    let root = fixture("export-name-fetch-names");
    let output = run(&[
        "fetches",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(function_name(&report, "/v1/news"), Value::Null);
    assert_eq!(
        function_name(&report, "/v1/rows"),
        Value::String("Page".to_string())
    );
}
