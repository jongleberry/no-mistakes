use super::common::{analyze_project, fixture};

#[test]
fn metadata_text_and_unrelated_switches_do_not_narrow_workers() {
    let report = analyze_project(&fixture("processor-dispatch"), None, &[]).unwrap();
    for name in [
        "unrelated",
        "inline",
        "ambiguous",
        "ambiguous-default",
        "inline-namespace",
        "factory-dynamic",
    ] {
        let worker = report
            .workers
            .iter()
            .find(|worker| worker.queue_name.as_deref() == Some(name))
            .unwrap();
        assert!(worker.wildcard, "{worker:?}");
        assert!(worker.jobs.is_empty(), "{worker:?}");
        assert!(
            !report
                .check
                .iter()
                .any(|finding| finding.queue_name.as_deref() == Some(name)),
            "{:?}",
            report.check
        );
    }
}

#[test]
fn literal_processor_dispatch_remains_precise() {
    let report = analyze_project(&fixture("processor-dispatch"), None, &[]).unwrap();
    for (name, jobs) in [
        ("literal", vec!["alpha", "beta"]),
        ("inline-literal", vec!["alpha"]),
        ("namespace-member", vec!["alpha", "beta"]),
        ("factory-literal", vec!["alpha", "beta"]),
        ("factory-default", vec!["alpha", "beta"]),
        (
            "imported",
            vec!["imported-alpha", "imported-beta", "imported-gamma"],
        ),
        ("imported-inline", vec!["imported-inline-job"]),
        ("local-constant", vec!["local-constant-job"]),
        ("alias", vec!["alpha", "beta"]),
    ] {
        let worker = report
            .workers
            .iter()
            .find(|worker| worker.queue_name.as_deref() == Some(name))
            .unwrap();
        assert!(!worker.wildcard, "{worker:?}");
        assert_eq!(worker.jobs, jobs, "{worker:?}");
    }
    for (queue, job) in [
        ("literal", "unhandled"),
        ("imported", "imported-unhandled"),
        ("imported-inline", "imported-inline-unhandled"),
    ] {
        assert!(
            report.check.iter().any(|finding| {
                finding.queue_name.as_deref() == Some(queue)
                    && finding.job.as_deref() == Some(job)
                    && finding.kind == "unmatched-producer"
            }),
            "{queue}: {:?}",
            report.check
        );
    }
}

#[test]
fn nonliteral_dispatch_keeps_wildcard_after_a_literal_branch() {
    let report = analyze_project(&fixture("processor-dispatch"), None, &[]).unwrap();
    for (name, expected) in [
        ("mixed", vec!["known"]),
        ("computed", vec!["known"]),
        ("computed-dynamic", vec!["known"]),
        ("comparison", vec!["known"]),
        ("cases", vec!["known"]),
        ("inline-mixed", vec!["known"]),
        ("forwarded", vec!["known"]),
        ("arrow", vec!["known"]),
        ("indirect", vec!["known"]),
        ("imported-unresolved", vec![]),
        ("imported-mixed", vec!["imported-inline-job"]),
        ("imported-file-unresolved", vec!["imported-alpha"]),
    ] {
        let worker = report
            .workers
            .iter()
            .find(|worker| worker.queue_name.as_deref() == Some(name))
            .unwrap();
        assert!(worker.wildcard, "{worker:?}");
        assert_eq!(worker.jobs, expected, "{worker:?}");
        assert!(
            !report
                .check
                .iter()
                .any(|finding| finding.queue_name.as_deref() == Some(name)
                    && finding.kind == "unmatched-producer"),
            "{:?}",
            report.check
        );
    }
}

#[test]
fn an_inner_callback_keeps_literal_jobs_and_reports_an_unmatched_producer() {
    let report = analyze_project(&fixture("processor-dispatch"), None, &[]).unwrap();
    let worker = report
        .workers
        .iter()
        .find(|worker| worker.queue_name.as_deref() == Some("callback"))
        .unwrap();
    assert!(!worker.wildcard, "{worker:?}");
    assert_eq!(worker.jobs, ["imp-a"], "{worker:?}");
    assert!(
        report.check.iter().any(|finding| {
            finding.queue_name.as_deref() == Some("callback")
                && finding.job.as_deref() == Some("zzz")
                && finding.kind == "unmatched-producer"
        }),
        "{:?}",
        report.check
    );
}
