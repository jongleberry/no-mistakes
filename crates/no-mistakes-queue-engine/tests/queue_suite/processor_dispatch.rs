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
fn comparison_processor_dispatch_remains_precise() {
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
        ("inequality-imported", vec!["imported-guard-job"]),
        (
            "imported-inequality-literal-guard",
            vec!["imported-literal-guard-job"],
        ),
        (
            "imported-inequality-local-guard",
            vec!["imported-local-guard-job"],
        ),
        (
            "imported-inequality-imported-guard",
            vec!["imported-guard-job"],
        ),
        ("inequality-literal", vec!["inequality-literal-job"]),
        ("inequality-throw", vec!["inequality-throw-job"]),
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
        ("inequality-imported", "imported-guard-unhandled"),
        (
            "imported-inequality-literal-guard",
            "imported-literal-guard-unhandled",
        ),
        (
            "imported-inequality-local-guard",
            "imported-local-guard-unhandled",
        ),
        (
            "imported-inequality-imported-guard",
            "imported-guard-job-unhandled",
        ),
        ("inequality-literal", "inequality-literal-unhandled"),
        ("inequality-throw", "inequality-throw-unhandled"),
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
fn dynamic_dispatch_keeps_wildcard_after_a_literal_branch() {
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
        ("inline-inequality-literal", vec![]),
        ("inline-inequality-local", vec![]),
        ("inline-inequality-imported", vec![]),
        ("imported-inequality-literal", vec![]),
        ("imported-inequality-local", vec![]),
        ("imported-inequality-imported", vec![]),
        ("imported-mutable-let", vec![]),
        ("imported-mutable-var", vec![]),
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

#[test]
fn only_unshadowed_constants_and_processor_entry_guards_narrow_dispatch() {
    let report = analyze_project(&fixture("processor-bindings"), None, &[]).unwrap();
    for name in [
        "conditional",
        "loop",
        "caught",
        "callback",
        "earlier",
        "successive",
        "throwing",
        "nested",
        "equal",
        "label",
        "guard",
        "mutable",
        "alias-shadow",
        "nested-filters",
        "error-argument",
    ] {
        let worker = report
            .workers
            .iter()
            .find(|w| w.queue_name.as_deref() == Some(name))
            .unwrap();
        assert!(worker.wildcard, "{worker:?}");
        assert!(
            !report
                .check
                .iter()
                .any(|row| row.queue_name.as_deref() == Some(name)),
            "{name}: {:?}",
            report.check
        );
    }
    for (name, job, kind) in [
        ("named", "send", "unmatched-worker"),
        ("renamed", "mail", "unmatched-worker-unresolved-producers"),
    ] {
        assert!(
            report.check.iter().any(|row| row.kind == kind
                && row.queue_name.as_deref() == Some(name)
                && row.job.as_deref() == Some(job)),
            "{:?}",
            report.check
        );
        assert!(
            report
                .check
                .iter()
                .any(|row| row.kind == "unmatched-producer"
                    && row.queue_name.as_deref() == Some(name)
                    && row.job.as_deref() == Some("other")),
            "{:?}",
            report.check
        );
    }
}

#[test]
fn dispatch_matrix_preserves_local_findings_and_imported_fallbacks() {
    let report = analyze_project(&fixture("processor-matrix"), None, &[]).unwrap();
    assert_eq!(report.workers.len(), 45);
    for worker in &report.workers {
        let name = worker.queue_name.as_deref().unwrap();
        let (source, form) = name.split_once('-').unwrap();
        // Local equality and switch fallbacks retain main's findings pending #10106.
        let wildcard = form == "mismatch"
            || (matches!(source, "import" | "renamed" | "barrel")
                && matches!(form, "after" | "else" | "default"));
        assert_eq!(worker.wildcard, wildcard, "{name}");
        let findings: Vec<_> = report
            .check
            .iter()
            .filter(|row| row.queue_name.as_deref() == Some(name))
            .map(|row| (row.kind.as_str(), row.job.as_deref()))
            .collect();
        if wildcard {
            assert!(findings.is_empty(), "{name}: {findings:?}");
        } else {
            assert_eq!(worker.jobs, ["send"], "{name}");
            assert_eq!(findings, [("unmatched-producer", Some("other"))], "{name}");
        }
    }
}

#[test]
fn processor_scope_and_declaration_order_preserve_dispatch_coverage() {
    let report = analyze_project(&fixture("processor-recall"), None, &[]).unwrap();
    assert_eq!(report.workers.len(), 151);
    let mut expected = vec!["data".to_owned()];
    for source in ["cast", "satisfies", "assertion", "late"] {
        for form in ["equal", "guard", "cases", "throws"] {
            expected.push(format!("{source}-{form}"));
        }
    }
    // Main uses the initial string even after reassignment or with fallback
    // work (#10106). Only the new guard requires a stable binding.
    for source in ["stable", "variable", "changed"] {
        for form in ["equal", "fallback", "cases", "handles", "throws"] {
            for suffix in ["", "-named", "-callback", "-external"] {
                expected.push(format!("{source}-{form}{suffix}"));
            }
        }
        if source != "changed" {
            expected.push(format!("{source}-guard"));
        }
    }
    let mut actual = Vec::new();
    for row in &report.check {
        assert_eq!(row.kind, "unmatched-producer", "{row:?}");
        assert_eq!(row.job.as_deref(), Some("send-invoice"), "{row:?}");
        actual.push(row.queue_name.clone().unwrap());
    }
    actual.sort();
    expected.sort();
    assert_eq!(actual, expected);
}
