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
    let exact = super::without_location_prefix("src/a.ts", 7, "src/a.ts:7: explain");
    assert_eq!(exact.text, "explain");
    assert_eq!(exact.column, None);
    let different_line = super::without_location_prefix("src/a.ts", 7, "src/a.ts:8: explain");
    assert_eq!(different_line.text, "src/a.ts:8: explain");
    assert_eq!(different_line.column, None);
}

#[test]
fn strips_a_column_bearing_location_prefix_without_dropping_the_column() {
    let exact = super::without_location_prefix("src/a.sql", 7, "src/a.sql:7:12: explain");
    assert_eq!(exact.text, "explain");
    assert_eq!(exact.column, Some(12));
    let no_space = super::without_location_prefix("src/a.sql", 7, "src/a.sql:7:12:explain");
    assert_eq!(no_space.text, "explain");
    assert_eq!(no_space.column, Some(12));
}

#[test]
fn location_preview_hides_locations_after_ten() {
    let locations = (1..=12).collect::<Vec<_>>();
    let refs = locations.iter().collect::<Vec<_>>();
    assert_eq!(
        super::locations_preview(
            &refs[..10],
            |line| line.to_string(),
            super::FullListPointer::CheckJson
        ),
        "1, 2, 3, 4, 5, 6, 7, 8, 9, 10"
    );
    assert_eq!(
        super::locations_preview(
            &refs,
            |line| line.to_string(),
            super::FullListPointer::CheckJson
        ),
        "1, 2, 3, 4, 5, 6, 7, 8, 9, 10, and 2 more; see all with `no-mistakes check --format json`"
    );
}

#[test]
fn location_preview_points_lock_sites_at_the_inventory() {
    let locations = (1..=11).collect::<Vec<_>>();
    let refs = locations.iter().collect::<Vec<_>>();
    assert_eq!(
        super::locations_preview(
            &refs,
            |line| line.to_string(),
            super::check_full_list_pointer("postgres-lock-written-rows-only")
        ),
        "1, 2, 3, 4, 5, 6, 7, 8, 9, 10, and 1 more; see all with `no-mistakes check --format json`; for all lock sites including baselined entries, use `no-mistakes postgres lock-inventory`"
    );
    assert!(matches!(
        super::check_full_list_pointer("postgres-no-offset"),
        super::FullListPointer::CheckJson
    ));
    assert_eq!(
        super::locations_preview(
            &refs,
            |line| line.to_string(),
            super::FullListPointer::QueuesCheckJson
        ),
        "1, 2, 3, 4, 5, 6, 7, 8, 9, 10, and 1 more; see all with `no-mistakes queues check --format json`"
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
