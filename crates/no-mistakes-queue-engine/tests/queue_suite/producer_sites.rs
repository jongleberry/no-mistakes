use super::common::{analyze_project, fixture};

fn assert_imported_dedup(name: &str) {
    let report = snapshot(name);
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
    let report = snapshot("conditional-priority-sites");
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
    let report = snapshot("conditional-priority-ranks");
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

fn snapshot(name: &str) -> no_mistakes_queue_engine::ProjectReport {
    let report = analyze_project(&fixture(name), None, &[]).unwrap();
    let findings: Vec<_> = report
        .check
        .iter()
        .filter(|f| matches!(f.kind.as_str(), "self-dedup-enqueue" | "mixed-priority"))
        .collect();
    let notes: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| d.message.starts_with("self-dedup enqueue was not judged"))
        .collect();
    let output = serde_json::json!({ "findings": findings, "notes": notes });
    insta::assert_snapshot!(name, serde_json::to_string_pretty(&output).unwrap());
    report
}

fn assert_cases(name: &str, lines: &[usize], notes: &[usize]) {
    let report = snapshot(name);
    let actual: Vec<_> = report
        .check
        .iter()
        .filter(|f| f.kind == "self-dedup-enqueue")
        .map(|f| f.line)
        .collect();
    let unjudged: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| d.message.starts_with("self-dedup enqueue was not judged"))
        .map(|d| d.line)
        .collect();
    assert_eq!(actual, lines);
    assert_eq!(unjudged, notes);
}

#[test]
fn imported_cases_add() {
    assert_cases("dedup-case-add", &[11], &[16]);
}

#[test]
fn imported_cases_add_and_wait() {
    assert_cases("dedup-case-wait", &[11], &[16]);
}

#[test]
fn imported_cases_configured_factory() {
    assert_cases("dedup-case-factory", &[11], &[16]);
}

#[test]
fn mixed_labels_fall_through_and_default_excludes_named_jobs() {
    assert_cases("dedup-case-fallthrough", &[10, 11, 16], &[]);
}

#[test]
fn reassigned_receiver_keeps_the_analysis_note() {
    assert_cases("dedup-reassigned", &[], &[6]);
}

#[test]
fn returned_enqueue_wrapper_respects_imported_cases() {
    assert_cases("dedup-case-wrapper", &[12], &[]);
}

#[test]
fn unresolved_labels_can_change_which_body_runs() {
    assert_cases("dedup-case-uncertain", &[], &[9, 12]);
}

fn matrix(name: &str) {
    let report = snapshot(name);
    let dispatch: Vec<_> = report
        .workers
        .iter()
        .filter(|w| w.file == "guards.ts")
        .map(|w| (w.line, &w.jobs, w.wildcard))
        .collect();
    insta::assert_snapshot!(
        format!("{name}-dispatch"),
        serde_json::to_string(&dispatch).unwrap()
    );
    for (file, expected) in [
        (
            "worker.ts",
            &[11, 12, 13, 14, 15, 17, 30, 31, 41, 46, 47, 50, 51][..],
        ),
        (
            "guards.ts",
            &[
                10, 18, 28, 36, 43, 48, 55, 61, 70, 80, 88, 97, 98, 104, 107, 108, 117, 126, 135,
                136,
            ][..],
        ),
    ] {
        let lines: Vec<_> = report
            .check
            .iter()
            .filter(|f| f.file == file && f.kind == "self-dedup-enqueue")
            .map(|f| f.line)
            .collect();
        assert_eq!(lines, expected, "{file}");
    }
    let notes: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| d.message.starts_with("self-dedup enqueue was not judged"))
        .map(|d| (d.file.as_str(), d.line))
        .collect();
    assert_eq!(notes, [19, 20, 21, 22, 36].map(|line| ("worker.ts", line)));
}

#[test]
fn matrix_add() {
    matrix("dedup-matrix-add");
}

#[test]
fn matrix_add_and_wait() {
    matrix("dedup-matrix-wait");
}

#[test]
fn matrix_configured_factory() {
    matrix("dedup-matrix-factory");
}

#[test]
fn matrix_returned_wrapper() {
    matrix("dedup-matrix-wrapper");
}

#[test]
fn both_abstentions_are_default_warnings() {
    let report = snapshot("dedup-check-warnings");
    assert!(report.check.is_empty(), "{:?}", report.check);
    let lines: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|note| no_mistakes_queue_engine::is_check_warning(note))
        .filter(|note| {
            note.message
                .starts_with("self-dedup enqueue was not judged")
        })
        .map(|note| note.line)
        .collect();
    assert_eq!(lines, [8, 10]);
}

#[test]
fn configured_member_exports_and_mutated_labels() {
    assert_cases("dedup-member-stability", &[12], &[19, 23]);
}
