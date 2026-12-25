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
fn strips_a_file_prefix_without_a_line() {
    let text = |file, message| super::without_location_prefix(file, 7, message).text;
    assert_eq!(text("app.yml", "app.yml: explain"), "explain");
    assert_eq!(text("app.yml", "app.yml:explain"), "app.yml:explain");
    assert_eq!(
        text("app.yml", "app.yml.bak: explain"),
        "app.yml.bak: explain"
    );
    assert_eq!(text("", ": explain"), ": explain");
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
        super::locations_preview(&refs[..10], |line| line.to_string()),
        "1, 2, 3, 4, 5, 6, 7, 8, 9, 10"
    );
    assert_eq!(
        super::locations_preview(&refs, |line| line.to_string())
            .split(" (see all with ")
            .next()
            .unwrap(),
        "1, 2, 3, 4, 5, 6, 7, 8, 9, 10, and 2 more"
    );
}

#[test]
fn location_preview_points_lock_sites_at_the_inventory() {
    let locations = (1..=11).collect::<Vec<_>>();
    let refs = locations.iter().collect::<Vec<_>>();
    let lock_preview =
        super::locations_preview_with_inventory(&refs, |line| line.to_string(), true);
    assert!(
        lock_preview.starts_with("1, 2, 3, 4, 5, 6, 7, 8, 9, 10, and 1 more (see all with "),
        "{lock_preview}"
    );
    assert!(
        lock_preview.contains(
            "; see lock sites in the configured inventory scope, including baselined entries, with `no-mistakes postgres lock-inventory`"
        ),
        "{lock_preview}"
    );
    assert!(lock_preview.ends_with(')'), "{lock_preview}");
    let queue_preview =
        super::locations_preview_with_inventory(&refs, |line| line.to_string(), false);
    assert!(
        !queue_preview.contains("postgres lock-inventory"),
        "{queue_preview}"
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

#[test]
fn json_command_quotes_scope_and_replaces_format() {
    let args = [
        "check",
        "--root",
        "a b's",
        "--config=x",
        "--only",
        "rule",
        "--format=human",
    ];
    assert_eq!(
        super::inventory_command(args.into_iter().map(Into::into)),
        r"`no-mistakes postgres lock-inventory --root 'a b'\''s' --config=x`"
    );
    assert!(
        super::inventory_command(["--root=a\nb"].into_iter().map(Into::into)).contains("same root")
    );
    assert_eq!(
        super::json_command(args.into_iter().map(Into::into)),
        if no_mistakes_invocation::platform::rerun::argument("a b's").is_none() {
            "the same invocation with --format json"
        } else {
            r"no-mistakes check --root 'a b'\''s' --config=x --only rule --format json"
        }
    );
    assert_eq!(
        super::json_command(["check", "a\nb"].into_iter().map(Into::into)),
        "the same invocation with --format json"
    );
}
