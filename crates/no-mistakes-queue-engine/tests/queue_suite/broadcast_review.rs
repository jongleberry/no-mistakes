use crate::common::{analyze_project, fixture};

#[test]
fn exported_factories_warn_only_for_possible_publishers() {
    let report = analyze_project(&fixture("glide-exported-publishers"), None, &[]).unwrap();
    let mut lines = report
        .producers
        .iter()
        .filter(|site| site.file.ends_with("publisher.ts") && site.queue_name.is_none())
        .map(|site| site.line)
        .collect::<Vec<_>>();
    lines.sort_unstable();
    assert_eq!(
        lines,
        [5, 6, 7, 8, 9, 10, 13, 14],
        "{:?}",
        report.diagnostics
    );
    let warnings = report
        .diagnostics
        .iter()
        .filter(|d| {
            d.file == "src/publisher.ts" && d.message == "dynamic or unresolved queue producer"
        })
        .map(|d| d.line)
        .collect::<Vec<_>>();
    assert_eq!(warnings, lines);
    assert!(
        !report
            .check
            .iter()
            .any(|finding| finding.kind == "unmatched-worker"),
        "{:?}",
        report.check
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|diag| diag.file == "src/filters.ts"
                && diag.message == "dynamic or unresolved queue worker"),
        "{:?}",
        report.diagnostics
    );
}

#[test]
fn named_subscriber_without_a_publisher_is_unmatched() {
    let report = analyze_project(&fixture("glide-subscriber-only"), None, &[]).unwrap();
    assert_eq!(
        report
            .check
            .iter()
            .map(|finding| finding.kind.as_str())
            .collect::<Vec<_>>(),
        ["unmatched-worker"]
    );
}
