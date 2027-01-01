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

#[test]
fn names_follow_the_referenced_declaration_across_scopes() {
    let report = analyze_project(&fixture("glide-lexical-names"), None, &[]).unwrap();
    let mut publishes = report
        .producers
        .iter()
        .filter(|site| site.file == "src/publisher.ts")
        .map(|site| (site.line, site.job.as_deref()))
        .collect::<Vec<_>>();
    publishes.sort();
    assert_eq!(
        publishes,
        [
            (8, Some("orders.created")),
            (11, None),
            (12, None),
            (13, None),
            (14, None),
            (16, None),
            (17, None),
            (18, None),
            (19, None),
            (25, Some("orders.inner")),
            (28, Some("orders.block")),
            (29, Some("orders.outer"))
        ]
    );
    let mut jobs = report
        .producers
        .iter()
        .filter(|site| site.file == "src/jobs.ts")
        .map(|site| (site.line, site.queue_name.as_deref(), site.job.as_deref()))
        .collect::<Vec<_>>();
    jobs.sort();
    assert_eq!(
        jobs,
        [
            (6, Some("mail"), Some("delivered")),
            (7, Some("mail"), Some("delivered")),
            (9, Some("mail"), Some("delivered")),
            (19, None, None),
            (21, None, None)
        ]
    );
    assert!(
        !report.check.iter().any(|finding| matches!(
            finding.kind.as_str(),
            "unmatched-producer" | "unmatched-worker"
        )),
        "{:?}",
        report.check
    );
    let mut workers = report
        .workers
        .iter()
        .filter(|site| site.file == "src/jobs.ts")
        .map(|site| (site.line, site.queue_name.as_deref()))
        .collect::<Vec<_>>();
    workers.sort();
    assert_eq!(
        workers,
        [(10, Some("mail")), (11, Some("mail")), (17, None)]
    );
}

#[test]
fn ordinary_queue_aliases_resolve_at_their_declaration() {
    let report = analyze_project(&fixture("glide-lexical-names"), None, &[]).unwrap();
    let mut jobs = report
        .producers
        .iter()
        .filter(|site| site.file == "src/aliases.ts")
        .map(|site| (site.line, site.job.as_deref()))
        .collect::<Vec<_>>();
    jobs.sort();
    assert_eq!(jobs, [(4, Some("ready")), (8, None)]);
}
