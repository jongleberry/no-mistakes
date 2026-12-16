use super::super::check_json_snapshot::assert_saved_fixture_report;
use super::rule;

#[test]
fn query_reached_per_item_callback_selection_check_json_snapshot() {
    check_selection(
        "callback-selection",
        "query_reached_per_item_callback_selection",
        &[19, 21, 23, 25, 48],
        &[32, 37, 39, 41, 42, 44, 49, 50, 52],
    );
}

#[test]
fn query_reached_per_item_callback_selection_members_check_json_snapshot() {
    check_selection(
        "callback-selection-members",
        "query_reached_per_item_callback_selection_members",
        &[20, 21, 23, 25],
        &[],
    );
}

#[test]
fn query_reached_per_item_awaited_branches_check_json_snapshot() {
    check_selection(
        "awaited-branches",
        "query_reached_per_item_awaited_branches",
        &[23],
        &[],
    );
}

#[test]
fn query_reached_per_item_callback_spreads_check_json_snapshot() {
    let result = assert_saved_fixture_report(
        "query_reached_per_item_callback_spreads",
        &[rule(
            "spreads",
            "query-reached-per-item/callback-spreads",
            ".no-mistakes.yml",
        )],
        &[],
        &["--include-suppressed"],
    );
    let report = &result["spreads"]["report"];
    let mut lines: Vec<_> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [43, 47, 51, 53, 55, 66, 69, 75]);
    let mut advisories: Vec<_> = report["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|advisory| {
            assert_eq!(advisory["causes"][0]["kind"], "unresolved-dispatch");
            advisory["line"].as_u64().unwrap()
        })
        .collect();
    advisories.sort_unstable();
    assert_eq!(advisories, [57, 58, 62, 64, 79, 81]);
    let mut suppressed: Vec<_> = report["suppressed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            (
                item["domain"].as_str().unwrap().to_owned(),
                item["line"].as_u64().unwrap(),
            )
        })
        .collect();
    suppressed.sort();
    assert_eq!(
        suppressed,
        vec![("advisories".to_owned(), 16), ("rules".to_owned(), 14),]
    );
}

fn check_selection(dir: &str, name: &str, expected: &[u64], unresolved: &[u64]) {
    let result = assert_saved_fixture_report(
        name,
        &[rule(
            "selection",
            &format!("query-reached-per-item/{dir}"),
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
    assert_eq!(lines, expected);
    let advisories = result["selection"]["report"]["advisories"]
        .as_array()
        .unwrap();
    let lines: Vec<_> = advisories
        .iter()
        .map(|advisory| {
            assert_eq!(advisory["causes"][0]["kind"], "unresolved-dispatch");
            advisory["line"].as_u64().unwrap()
        })
        .collect();
    assert_eq!(lines, unresolved);
}

#[test]
fn query_reached_per_item_projection_check_json_snapshot() {
    let result = assert_saved_fixture_report(
        "query_reached_per_item_projection",
        &[
            rule(
                "captures",
                "query-reached-per-item/forward-captures",
                ".no-mistakes.yml",
            ),
            rule(
                "members",
                "query-reached-per-item/spread-members",
                ".no-mistakes.yml",
            ),
            rule(
                "defaults",
                "query-reached-per-item/projected-defaults",
                ".no-mistakes.yml",
            ),
        ],
        &[],
        &["--include-suppressed"],
    );
    for (case, expected) in [
        ("captures", [13, 24, 56, 91, 106, 148].as_slice()),
        ("members", &[16, 18, 38, 40, 42]),
        ("defaults", &[7]),
    ] {
        let findings = result[case]["report"]["rules"].as_array().unwrap();
        let mut lines: Vec<_> = findings
            .iter()
            .map(|item| item["line"].as_u64().unwrap())
            .collect();
        lines.sort_unstable();
        assert_eq!(lines, expected, "{case}");
    }
    let members = &result["members"]["report"];
    assert!(members["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| { item["line"] == 26 && item["causes"][0]["kind"] == "unresolved-dispatch" }));
    assert_eq!(members["suppressed"].as_array().unwrap().len(), 3);
}
