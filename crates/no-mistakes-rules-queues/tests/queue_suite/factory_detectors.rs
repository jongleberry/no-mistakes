use super::common::{analyze_project, fixture, suppress_queue_findings};
use no_mistakes_rule_kernel::config::queues::ProjectWaitScopes;
use no_mistakes_rules_queues::extract::waits_in_scope;
use no_mistakes_rules_queues::graph_model::CheckFinding;
use std::path::Path;

#[test]
fn detector_gaps_report_renamed_jobs_member_waits_and_wrapper_options() {
    let root = fixture("factory-detectors");
    let report = analyze_project(&root, None, &[]).unwrap();
    let count = |findings: &[CheckFinding], suffix: &str, kind: &str| {
        findings
            .iter()
            .filter(|finding| finding.file.ends_with(suffix) && finding.kind == kind)
            .count()
    };
    assert!(
        count(
            &report.check,
            "workers/renamed-param.mts",
            "self-dedup-enqueue"
        ) >= 3,
        "renamed, destructured, and later `job` params should dedup, check: {:?}",
        report.check
    );
    assert_eq!(
        count(
            &report.check,
            "enqueues/wrapper-dedup.mts",
            "self-dedup-enqueue"
        ),
        1,
        "wrapper options should dedup, check: {:?}",
        report.check
    );
    assert!(
        count(&report.check, "enqueues/wrapper-dedup.mts", "debounce-ttl") >= 1,
        "wrapper options should see debounce ttl, check: {:?}",
        report.check
    );
    let wrapper_abstentions = report
        .diagnostics
        .iter()
        .filter(|diagnostic| {
            diagnostic.file.ends_with("enqueues/wrapper-dedup.mts")
                && diagnostic
                    .message
                    .contains("debounce-ttl was not judged because deduplication options")
        })
        .count();
    assert!(
        wrapper_abstentions >= 2,
        "dynamic mode and an unknown options spread should abstain, diagnostics: {:?}",
        report.diagnostics
    );
    assert_eq!(
        count(&report.check, "routes/member-wait.mts", "enqueue-and-wait"),
        2,
        "member and identifier waits should both be reported, check: {:?}",
        report.check
    );
    assert_eq!(
        count(&report.check, "routes/next-line.mts", "enqueue-and-wait"),
        2
    );
    assert_eq!(
        count(
            &report.check,
            "workers/ignored-wait.mts",
            "enqueue-and-wait"
        ),
        0,
        "waits outside waitScopes are not findings, check: {:?}",
        report.check
    );
    assert!(count(&report.check, "workers/disabled.mts", "self-dedup-enqueue") >= 1);
    assert_eq!(
        count(
            &report.check,
            "workers/nested-callback.mts",
            "self-dedup-enqueue"
        ),
        1,
        "only a nested parameter named `job` dedups, check: {:?}",
        report.check
    );
    for job in ["p1", "p2", "p3", "p5", "p8"] {
        assert!(
            report.check.iter().any(|finding| {
                finding.file.ends_with("workers/wrapped-processor.mts")
                    && finding.kind == "self-dedup-enqueue"
                    && finding.job.as_deref() == Some(job)
            }),
            "{job} should dedup through a wrapped processor, check: {:?}",
            report.check
        );
    }

    let mut findings = report.check;
    suppress_queue_findings(&root, &mut findings);
    assert_eq!(
        count(&findings, "workers/disabled.mts", "self-dedup-enqueue"),
        0
    );
    assert_eq!(
        count(&findings, "routes/next-line.mts", "enqueue-and-wait"),
        1
    );
    assert_eq!(
        findings
            .iter()
            .find(|finding| finding.file.ends_with("routes/next-line.mts"))
            .unwrap()
            .line,
        6
    );
    assert!(count(&findings, "workers/renamed-param.mts", "self-dedup-enqueue") >= 3);
}

#[test]
fn wait_scopes_narrow_to_configured_globs() {
    let repo = Path::new("/repo");
    let routes = ProjectWaitScopes {
        root: String::new(),
        scopes: vec!["routes/**".to_string()],
    };
    let broken = ProjectWaitScopes {
        root: String::new(),
        scopes: vec!["[".to_string()],
    };
    assert!(waits_in_scope(Path::new("routes/a.mts"), repo, &[]));
    assert!(waits_in_scope(
        Path::new("/repo/routes/a.mts"),
        repo,
        std::slice::from_ref(&routes)
    ));
    assert!(!waits_in_scope(
        Path::new("/repo/workers/a.mts"),
        repo,
        std::slice::from_ref(&routes)
    ));
    assert!(waits_in_scope(
        Path::new("anywhere.mts"),
        repo,
        std::slice::from_ref(&broken)
    ));
}
