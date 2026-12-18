#[test]
fn groups_preserve_first_occurrence_order() {
    let findings = [
        ("rule-a", "one"),
        ("rule-b", "other"),
        ("rule-a", "one"),
        ("rule-a", "two"),
    ];
    let groups = super::group_by(&findings, |finding| *finding);
    let sizes = groups.iter().map(|group| group.len()).collect::<Vec<_>>();
    assert_eq!(sizes, [2, 1, 1]);
    assert_eq!(groups[0][1].1, "one");
    assert_eq!(groups[1][0].1, "other");
    assert_eq!(groups[2][0].1, "two");
}

#[test]
fn strips_only_an_exact_redundant_location_prefix() {
    assert_eq!(
        super::without_location_prefix("src/a.ts", 7, "src/a.ts:7: explain"),
        "explain"
    );
    assert_eq!(
        super::without_location_prefix("src/a.ts", 7, "src/a.ts:8: explain"),
        "src/a.ts:8: explain"
    );
}

#[test]
fn location_preview_hides_locations_after_ten() {
    let locations = (1..=12).collect::<Vec<_>>();
    let refs = locations.iter().collect::<Vec<_>>();
    assert_eq!(
        super::locations_preview(&refs[..10], |line| line.to_string()),
        "1, 2, 3, 4, 5, 6, 7, 8, 9, 10"
    );
    assert_eq!(
        super::locations_preview(&refs, |line| line.to_string()),
        "1, 2, 3, 4, 5, 6, 7, 8, 9, 10, and 2 more"
    );
}

#[test]
fn summary_pluralizes_counts() {
    assert_eq!(
        super::outcome_summary("check", true, 1, 2),
        "check failed: 1 blocking finding, 2 advisories"
    );
    assert_eq!(
        super::outcome_summary("check", true, 0, 1),
        "check failed: 0 blocking findings, 1 advisory"
    );
    assert_eq!(
        super::outcome_summary("check", false, 0, 1),
        "check passed: 0 blocking findings, 1 advisory"
    );
}
