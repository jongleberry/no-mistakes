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

#[test]
fn factory_implementations_leave_one_site_per_call() {
    let report = analyze_project(&fixture("factory-implementations"), None, &[]).unwrap();
    assert!(report.diagnostics.is_empty(), "{report:#?}");
    assert!(report.check.is_empty(), "{report:#?}");
    assert_eq!(report.producers.len(), 1);
    assert_eq!(report.workers.len(), 1);
    assert_eq!(report.producers[0].file, "src/use.ts");
    assert_eq!(report.producers[0].job.as_deref(), Some("welcome"));
    assert_eq!(report.workers[0].file, "src/use.ts");
    assert!(
        report
            .edges
            .iter()
            .any(|edge| { edge.from == "src/use.ts" && edge.to == "src/queue.ts#welcome" }),
        "{report:#?}"
    );
}

#[test]
fn factory_implementations_preserve_unresolved_sites() {
    let report = analyze_project(&fixture("factory-implementation-controls"), None, &[]).unwrap();
    assert!(
        report.check.iter().any(|finding| {
            finding.kind == "debounce-ttl"
                && finding.file == "src/wrappers.ts"
                && finding.line == 10
        }),
        "{report:#?}"
    );
    let mut sites = report
        .diagnostics
        .iter()
        .filter(|note| note.message.starts_with("dynamic or unresolved"))
        .map(|note| (note.file.as_str(), note.line))
        .collect::<Vec<_>>();
    sites.sort_unstable();
    assert_eq!(
        sites,
        [
            ("src/use.ts", 5),       // Dynamic imported worker call.
            ("src/use.ts", 6),       // Dynamic imported enqueue call.
            ("src/use.ts", 10),      // Private lookalike.
            ("src/use.ts", 12),      // Named factory call with a different local name.
            ("src/wrappers.ts", 7),  // Shadowed receiver.
            ("src/wrappers.ts", 9),  // Separate nested operation.
            ("src/wrappers.ts", 14), // Different processor.
            ("src/wrappers.ts", 20), // Reassigned job.
        ],
        "{report:#?}"
    );
}

#[test]
fn factory_implementations_keep_notes_for_unrecorded_calls() {
    let report = analyze_project(&fixture("factory-unsupported"), None, &[]).unwrap();
    let mut sites = report
        .diagnostics
        .iter()
        .filter(|note| note.message.starts_with("dynamic or unresolved"))
        .map(|note| (note.file.as_str(), note.line))
        .collect::<Vec<_>>();
    sites.sort_unstable();
    assert_eq!(
        sites,
        [
            ("src/also.ts", 2),
            ("src/also.ts", 3),
            ("src/indirect.ts", 4),
            ("src/indirect.ts", 7),
            ("src/local.ts", 3),
            ("src/local.ts", 6),
            ("src/mixed.ts", 2),
            ("src/namespace.ts", 2),
            ("src/overlap.ts", 2),
            ("src/renamed.ts", 3),
            ("src/renamed.ts", 6),
        ],
        "{report:#?}"
    );
}

#[test]
fn factory_implementations_preserve_unmatched_abstention() {
    let report = analyze_project(&fixture("factory-unmatched"), None, &[]).unwrap();
    assert!(report.check.is_empty(), "{report:#?}");
    assert_eq!(report.diagnostics.len(), 1, "{report:#?}");
    assert!(report.diagnostics[0]
        .message
        .contains("unmatched-producer was not judged"));
}

#[test]
fn factory_implementations_cover_multiline_processor_arguments() {
    let report = analyze_project(&fixture("factory-multiline"), None, &[]).unwrap();
    assert!(report.diagnostics.is_empty(), "{report:#?}");
    assert_eq!(report.workers.len(), 1);
    assert_eq!(report.workers[0].file, "src/named.ts");
}

#[test]
fn factory_implementations_keep_warnings_for_module_access() {
    for case in [
        "factory-dynamic-import",
        "factory-require",
        "factory-namespace-export",
    ] {
        let report = analyze_project(&fixture(case), None, &[]).unwrap();
        let warnings = report
            .diagnostics
            .iter()
            .filter(|note| note.file == "src/factory.ts")
            .map(|note| (note.line, note.message.as_str()))
            .collect::<Vec<_>>();
        assert_eq!(
            warnings,
            [
                (4, "cannot determine queue processor path"),
                (4, "dynamic or unresolved queue worker"),
            ],
            "{case}"
        );
    }
}
