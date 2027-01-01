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
    let exempt = result["exempt_cursor"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(exempt.iter().all(|finding| !matches!(
        finding["file"].as_str(),
        Some("src/once.mts" | "src/paging.mts" | "src/db.mts")
    )));
}

#[test]
fn recursion_proofs_cover_every_site_and_sink() {
    let dir = "query-reached-per-item/recursion-review";
    let result = assert_saved_fixture_report(
        "query_reached_per_item_recursion_proofs",
        &[
            rule("filtered", dir, "filtered.yml"),
            rule("checked", dir, "on-exempt-cursor.yml"),
            rule("ignore", dir, "ignore.yml"),
        ],
        &[],
        &[],
    );
    let names = |label: &str, uncertain: bool| {
        result[label]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| {
                r["message"]
                    .as_str()
                    .unwrap()
                    .starts_with("recursive call is unanalyzable")
                    == uncertain
            })
            .map(|r| r["import"].as_str().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(names("filtered", false), ["stepB"]);
    assert_eq!(
        names("checked", false),
        [
            "allKnown",
            "alternate",
            "alternate",
            "stepB",
            "stepA",
            "extra",
            "indirect",
            "missing",
            "moving"
        ]
    );
    assert_eq!(
        names("checked", true),
        ["callback", "cases", "coerced", "mixed", "mutated", "template"]
    );
    assert!(names("ignore", true).is_empty());
}
