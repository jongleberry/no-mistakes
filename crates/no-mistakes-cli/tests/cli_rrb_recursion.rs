use super::super::check_json_snapshot::assert_saved_fixture_report;
use super::rule;

#[test]
fn query_reached_per_item_recursion_check_json_snapshot() {
    let dir = "query-reached-per-item/recursion";
    let result = assert_saved_fixture_report(
        "query_reached_per_item_recursion",
        &[
            rule("off", dir, "off.yml"),
            rule("on", dir, "on.yml"),
            rule("exempt_cursor", dir, "on-exempt-cursor.yml"),
            rule("advise", dir, "advise.yml"),
            rule("ignore", dir, "ignore.yml"),
        ],
        &[],
        &[],
    );
    let off_rules = result["off"]["report"]["rules"].as_array().unwrap();
    assert_eq!(off_rules.len(), 1);
    assert_eq!(off_rules[0]["file"], "src/direct.mts");
    assert_eq!(off_rules[0]["line"], 4);
}
