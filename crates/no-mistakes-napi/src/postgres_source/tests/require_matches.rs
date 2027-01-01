use super::super::postgres_require_matches_json_impl;
use super::{json, read_json, Path, Value};

#[test]
fn supplied_match_variants_keep_partial_diagnostics_and_counts() {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/napi/postgres-require-matches");
    let mut request = read_json(&dir.join("matches.json"));
    request["inputs"].as_array_mut().unwrap().extend(
        read_json(&dir.join("more.json"))
            .as_array()
            .unwrap()
            .iter()
            .cloned(),
    );
    let _: napi::bindgen_prelude::AsyncTask<crate::async_task::PureJsonTask> =
        crate::postgres_source::postgres_require_matches_json(
            serde_json::to_vec(&request).unwrap().into(),
        );
    let reports: Vec<Value> =
        serde_json::from_str(&postgres_require_matches_json_impl(request.clone()).unwrap())
            .unwrap();
    assert_eq!(reports.len(), 12);
    for (input, report) in request["inputs"].as_array().unwrap().iter().zip(&reports) {
        assert_eq!(report["fileName"], input["fileName"]);
    }
    assert_eq!(reports[0]["status"], "valid");
    assert_eq!(reports[1]["status"], "noProtectedReads");
    assert_eq!(reports[2]["violations"][0]["line"], 1);
    assert_eq!(reports[3]["incompleteReasons"], json!(["unproven-match"]));
    assert_eq!(reports[4]["matchedReads"], 2);
    assert_eq!(reports[8]["status"], "violation");
    assert_eq!(reports[8]["incompleteReasons"], json!(["parse-error"]));
    assert_eq!(reports[9]["status"], "incomplete");
    assert_eq!(
        reports[10]["incompleteReasons"],
        json!(["incomplete-query"])
    );
    assert_eq!(reports[11]["incompleteReasons"], json!(["no-statement"]));
    request["inputs"][0]["fileName"] = json!(" ");
    assert!(postgres_require_matches_json_impl(request)
        .unwrap_err()
        .reason
        .contains("fileName"));
}
