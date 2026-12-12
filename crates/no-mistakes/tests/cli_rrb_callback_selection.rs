use super::super::check_json_snapshot::assert_saved_fixture_report;
use super::rule;

#[test]
fn query_reached_per_item_callback_selection_check_json_snapshot() {
    let result = assert_saved_fixture_report(
        "query_reached_per_item_callback_selection",
        &[rule(
            "selection",
            "query-reached-per-item/callback-selection",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
    let findings = result["selection"]["report"]["rules"].as_array().unwrap();
    let lines: Vec<_> = findings
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    assert_eq!(lines, [18, 20, 22, 24]);
}
