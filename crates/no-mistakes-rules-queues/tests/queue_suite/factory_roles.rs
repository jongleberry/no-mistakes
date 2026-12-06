use super::common::{analyze_project, fixture};

#[test]
fn configured_factory_roles_resolve_aliases_and_name_dead_jobs() {
    let root = fixture("factory-roles");
    let report = analyze_project(&root, None, &[]).unwrap();
    let kinds = report
        .check
        .iter()
        .map(|finding| finding.kind.as_str())
        .collect::<Vec<_>>();
    assert!(
        report
            .edges
            .iter()
            .any(|edge| { edge.from.contains("enqueues/page") && edge.to.contains("#page") }),
        "page producer should reach the worker, edges: {:?}",
        report.edges
    );
    assert!(
        report.check.iter().any(|finding| {
            finding.kind == "unmatched-producer"
                && finding.queue_name.as_deref() == Some("unattended")
        }),
        "a producer without a worker should be unmatched, check: {:?}",
        report.check
    );
    assert!(!report.check.iter().any(|finding| {
        finding.kind == "unmatched-producer" && finding.queue_name.as_deref() == Some("background")
    }));
    assert!(
        report.check.iter().any(|finding| {
            finding.kind == "unmatched-worker-unresolved-producers"
                && finding.job.as_deref() == Some("stale")
                && finding.message.contains("workers/worker.ts:")
        }),
        "stale handler should abstain while a producer job is unresolved, check: {:?}",
        report.check
    );
    assert!(
        kinds.contains(&"self-dedup-enqueue"),
        "active-job dedup should be reported, check: {:?}",
        report.check
    );
    assert!(
        kinds.contains(&"queue-cycle"),
        "a producer/worker loop should be reported, check: {:?}",
        report.check
    );
    assert!(
        kinds.contains(&"debounce-ttl"),
        "debounce ttl should be reported, check: {:?}",
        report.check
    );
    assert!(
        kinds.contains(&"enqueue-and-wait"),
        "addAndWait should be reported, check: {:?}",
        report.check
    );
    assert!(
        report.diagnostics.iter().any(|diagnostic| {
            diagnostic
                .message
                .contains("enqueue factory queue argument is not a local binding")
        }),
        "a non-binding enqueue argument should be a diagnostic, diagnostics: {:?}",
        report.diagnostics
    );
}
