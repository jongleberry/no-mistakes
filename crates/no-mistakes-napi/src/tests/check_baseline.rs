use crate::{check_json_impl, cli_parity::write_check_baseline_json_impl, options::test_json_arg};
use serde_json::{json, Value};
use std::path::PathBuf;

#[test]
fn check_baseline_writer_and_batched_check_share_the_cli_contract() {
    let fixtures =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/check-baseline");
    let root = no_mistakes::test_support::materialize_saved_fixture(&fixtures.join("initial"));
    let options = json!({"root": root.path()});
    let written: Value = serde_json::from_str(
        &write_check_baseline_json_impl(test_json_arg(options.to_string())).unwrap(),
    )
    .unwrap();
    assert_eq!(written["baselineRatchet"]["baselineUpdated"], true);
    assert_eq!(written["baselineRatchet"]["new"], json!([]));
    assert!(root.path().join(".no-mistakes/.baseline.json").is_file());

    let root = fixtures.join("current");
    let standalone: Value = serde_json::from_str(
        &check_json_impl(test_json_arg(json!({"root": root}).to_string())).unwrap(),
    )
    .unwrap();
    let batched: Value = serde_json::from_str(
        &crate::analyze_project::analyze_project_json_impl(test_json_arg(
            json!({"root": root, "reports": [{"type": "check"}]}).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(batched["reports"][0]["result"], standalone);
    assert!(!standalone["baselineRatchet"]["new"]
        .as_array()
        .unwrap()
        .is_empty());
}
