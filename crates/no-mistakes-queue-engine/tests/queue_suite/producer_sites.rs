use super::common::{analyze_project, fixture};

fn assert_imported_dedup(name: &str) {
    let report = analyze_project(&fixture(name), None, &[]).unwrap();
    let findings: Vec<_> = report
        .check
        .iter()
        .filter(|finding| finding.kind == "self-dedup-enqueue")
        .map(|finding| {
            (
                finding.line,
                finding.job.as_deref(),
                finding.message.as_str(),
            )
        })
        .collect();
    assert_eq!(findings, [(6, Some("pack"), "enqueue of the active job reuses its deduplication id or job id, so the queue drops the add while that job is active")]);
}

#[test]
fn imported_add() {
    assert_imported_dedup("imported-dedup-add");
}

#[test]
fn imported_add_and_wait() {
    assert_imported_dedup("imported-dedup-addAndWait");
}

#[test]
fn conditional_scheduler_counts_calls_even_on_the_same_line() {
    let report = analyze_project(&fixture("conditional-priority-sites"), None, &[]).unwrap();
    let mut findings: Vec<_> = report
        .check
        .iter()
        .filter(|finding| finding.kind == "mixed-priority")
        .map(|finding| (finding.line, finding.message.as_str()))
        .collect();
    findings.sort_unstable();
    let plain = r#"queue "orders" mixes priority 0 and priority > 0; this producer enqueues with priority 0 while other producers set a priority greater than 0: orders.ts:6 (rush, priority 3), orders.ts:7 (fast, priority 2)"#;
    assert_eq!(
        findings,
        [
            (5, plain),
            (5, plain),
            (
                6,
                r#"queue "orders" mixes priority 0 and priority > 0; this producer sets priority 3 while other producers enqueue with priority 0: orders.ts:5, orders.ts:5"#
            ),
            (
                7,
                r#"queue "orders" mixes priority 0 and priority > 0; this producer sets priority 2 while other producers enqueue with priority 0: orders.ts:5, orders.ts:5"#
            ),
        ]
    );
}

#[test]
fn conditional_scheduler_reports_only_shared_details() {
    let report = analyze_project(&fixture("conditional-priority-ranks"), None, &[]).unwrap();
    let mut findings: Vec<_> = report
        .check
        .iter()
        .filter(|finding| finding.kind == "mixed-priority")
        .map(|finding| {
            (
                finding.line,
                finding.job.as_deref(),
                finding.message.as_str(),
            )
        })
        .collect();
    findings.sort_unstable();
    assert_eq!(
        findings,
        [
            (
                4,
                Some("plain"),
                r#"queue "orders" mixes priority 0 and priority > 0; this producer enqueues with priority 0 while other producers set a priority greater than 0: orders.ts:5"#
            ),
            (
                5,
                None,
                r#"queue "orders" mixes priority 0 and priority > 0; this producer sets a priority greater than 0 while other producers enqueue with priority 0: orders.ts:4 (plain)"#
            ),
        ]
    );
}
