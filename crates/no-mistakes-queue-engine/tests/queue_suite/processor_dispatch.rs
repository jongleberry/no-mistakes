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
    assert!(
        report
            .check
            .iter()
            .any(|finding| finding.queue_name.as_deref() == Some("literal")
                && finding.job.as_deref() == Some("unhandled")
                && finding.kind == "unmatched-producer"),
        "{:?}",
        report.check
    );
}

#[test]
fn nonliteral_dispatch_keeps_wildcard_after_a_literal_branch() {
    let report = analyze_project(&fixture("processor-dispatch"), None, &[]).unwrap();
    for name in [
        "mixed",
        "computed",
        "computed-dynamic",
        "comparison",
        "cases",
        "inline-mixed",
        "forwarded",
        "arrow",
        "indirect",
    ] {
        let worker = report
            .workers
            .iter()
            .find(|worker| worker.queue_name.as_deref() == Some(name))
            .unwrap();
        assert!(worker.wildcard, "{worker:?}");
        assert_eq!(worker.jobs, ["known"], "{worker:?}");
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

#[test]
fn literal_dispatch_keeps_the_unmatched_invoice() {
    for form in ["switch", "if", "bind", "object"] {
        let report = analyze_project(&fixture(&format!("dispatch-{form}")), None, &[]).unwrap();
        let worker = &report.workers[0];
        assert_eq!(worker.jobs, ["send-email"], "{form}");
        assert!(
            report
                .edges
                .iter()
                .any(|edge| edge.from.ends_with("#send-email")),
            "{form}"
        );
        assert!(
            report.check.iter().any(|finding| {
                finding.kind == "unmatched-producer"
                    && finding.job.as_deref() == Some("send-invoice")
            }),
            "{form}: {:?}",
            report.check
        );
    }
}

#[test]
fn only_uses_reachable_by_other_names_make_dispatch_uncertain() {
    let report = analyze_project(&fixture("dispatch-paths"), None, &[]).unwrap();
    for (name, jobs) in [
        ("guard", vec!["email"]),
        ("group", vec!["email", "sms"]),
        ("chain", vec!["email", "sms"]),
    ] {
        let worker = report
            .workers
            .iter()
            .find(|worker| worker.queue_name.as_deref() == Some(name))
            .unwrap();
        assert_eq!(worker.jobs, jobs, "{name}");
        assert!(!worker.wildcard, "{worker:?}");
    }
    for name in ["before", "after", "fallback", "default", "closure"] {
        let worker = report
            .workers
            .iter()
            .find(|worker| worker.queue_name.as_deref() == Some(name))
            .unwrap();
        assert!(worker.wildcard, "{worker:?}");
    }
}

#[test]
fn both_workers_read_a_shared_processor() {
    let report = analyze_project(&fixture("dispatch-shared"), None, &[]).unwrap();
    assert_eq!(report.workers.len(), 2);
    for job in ["one", "two"] {
        assert!(
            report
                .edges
                .iter()
                .any(|edge| edge.from.ends_with(&format!("#{job}"))),
            "{job}"
        );
    }
}

#[test]
fn an_unread_arm_keeps_the_email_edge_without_rejecting_invoices() {
    for form in ["conditional", "named-conditional"] {
        let report = analyze_project(&fixture(&format!("dispatch-{form}")), None, &[]).unwrap();
        assert!(report.check.is_empty(), "{form}: {:?}", report.check);
        assert!(
            report
                .edges
                .iter()
                .any(|edge| edge.from.ends_with("#send-email")),
            "{form}"
        );
        assert!(
            !report
                .edges
                .iter()
                .any(|edge| edge.from.ends_with("#send-invoice")),
            "{form}"
        );
    }
}

#[test]
fn only_exhaustive_filters_can_exclude_an_invoice() {
    let report = analyze_project(&fixture("dispatch-alternatives"), None, &[]).unwrap();
    assert_eq!(report.workers.len(), 104);
    for worker in &report.workers {
        let name = worker.queue_name.as_deref().unwrap();
        let filtered = name.ends_with("-filtered");
        assert_eq!(worker.wildcard, !filtered, "{name}");
        if filtered {
            assert_eq!(worker.jobs, ["send-email", "send-text"], "{name}");
        } else {
            assert_eq!(worker.jobs, ["send-email"], "{name}");
        }
        let findings: Vec<_> = report
            .check
            .iter()
            .filter(|f| f.queue_name.as_deref() == Some(name))
            .map(|f| (f.kind.as_str(), f.job.as_deref()))
            .collect();
        if filtered {
            assert_eq!(
                findings,
                [("unmatched-producer", Some("send-invoice"))],
                "{name}"
            );
        } else {
            assert!(findings.is_empty(), "{name}: {findings:?}");
        }
    }
    for (job, file) in [("send-email", "email.ts"), ("send-text", "text.ts")] {
        assert!(
            report
                .edges
                .iter()
                .any(|e| e.from.ends_with(&format!("#{job}")) && e.to == file),
            "{job}"
        );
    }
}
