use super::common::{analyze_project, fixture};

#[test]
fn shared_file_workers_and_other_queue_dedup_are_not_findings() {
    let report = analyze_project(&fixture("factory-roles-false-positives"), None, &[]).unwrap();
    assert!(
        !report
            .check
            .iter()
            .any(|finding| finding.kind == "queue-cycle"),
        "two workers in one file should not share enqueues, check: {:?}",
        report.check
    );
    assert!(
        !report.check.iter().any(|finding| {
            finding.kind == "self-dedup-enqueue" && finding.file.contains("other-queue-dedup")
        }),
        "an add on another queue should not be self-dedup, check: {:?}",
        report.check
    );
    assert!(
        report.check.iter().any(|finding| {
            finding.kind == "self-dedup-enqueue"
                && finding.file.contains("same-queue-dedup")
                && finding.job.as_deref() == Some("x")
        }),
        "the same queue should still report self-dedup, check: {:?}",
        report.check
    );
    assert!(
        !report.check.iter().any(|finding| {
            finding.kind == "self-dedup-enqueue" && finding.job.as_deref() == Some("y")
        }),
        "a same-line addBulk that records nothing should not mark the previous add, check: {:?}",
        report.check
    );
    assert!(
        report.diagnostics.iter().any(|diagnostic| {
            diagnostic.file.contains("same-queue-dedup")
                && diagnostic
                    .message
                    .contains("was not judged because the worker queue or the target queue")
        }),
        "an unresolved target should abstain, diagnostics: {:?}",
        report.diagnostics
    );
}

#[test]
fn top_level_enqueue_beside_workers_does_not_create_a_queue_cycle() {
    let report = analyze_project(&fixture("factory-roles-false-positives"), None, &[]).unwrap();
    assert!(report.producers.iter().any(|producer| {
        producer.file.ends_with("top-level-add.mts") && producer.job.as_deref() == Some("x")
    }));
    assert!(
        !report
            .check
            .iter()
            .any(|finding| finding.kind == "queue-cycle"),
        "a top-level enqueue beside two workers must not be attributed to either processor: {:?}",
        report.check
    );
}
