use crate::common::{analyze_project, fixture};

#[test]
fn member_fields_follow_owners_and_barrels() {
    let report = analyze_project(&fixture("glide-member-receivers"), None, &[]).unwrap();
    let mut producers = report
        .producers
        .iter()
        .map(|site| {
            (
                site.job.as_deref().unwrap_or("?"),
                site.queue_name.as_deref(),
            )
        })
        .collect::<Vec<_>>();
    producers.sort();
    assert_eq!(
        producers,
        [
            ("default-instance", Some("outbox")),
            ("dynamic", None),
            ("ignore", None),
            ("ignore", None),
            ("ignore", None),
            ("ignore", None),
            ("ignore", None),
            ("ignore", None),
            ("instance-send", Some("instance")),
            ("letter", Some("mail")),
            ("local", Some("outbox")),
            ("local-dynamic", None),
            ("local-flow", Some("audit")),
            ("namespace-default", Some("outbox")),
            ("namespace-queue", Some("mail")),
            ("nested-namespace", Some("mail")),
            ("orders.created", Some("orders")),
            ("orders.updated", Some("orders")),
            ("parent", Some("audit")),
            ("re-exported", Some("outbox")),
            ("record", Some("audit")),
            ("send", Some("outbox")),
            ("static-send", Some("static")),
        ]
    );
    let mut unknown = report
        .diagnostics
        .iter()
        .filter(|d| d.message == "dynamic or unresolved queue producer")
        .map(|d| (d.file.as_str(), d.line))
        .collect::<Vec<_>>();
    unknown.sort_unstable();
    assert_eq!(
        unknown,
        [
            ("src/local.ts", 22),
            ("src/local.ts", 25),
            ("src/negative.ts", 9),
            ("src/negative.ts", 11),
            ("src/negative.ts", 22),
            ("src/negative.ts", 25),
            ("src/other.ts", 10),
            ("src/use.ts", 8)
        ]
    );
    assert!(
        !report
            .diagnostics
            .iter()
            .any(|d| d.message.contains("multiple definition files")),
        "{:?}",
        report.diagnostics
    );
    assert_eq!(report.workers.len(), 6);
    assert!(
        report
            .workers
            .iter()
            .all(|worker| worker.queue_name.is_some()),
        "{:?}",
        report.workers
    );
}

#[test]
fn member_fields_report_missing_worker() {
    let report = analyze_project(&fixture("glide-member-unmatched"), None, &[]).unwrap();
    assert!(
        report
            .check
            .iter()
            .any(|row| row.kind == "unmatched-producer" && row.job.as_deref() == Some("send")),
        "{:?}",
        report.check
    );
}

#[test]
fn namespace_and_field_reads_keep_the_defining_files_defaults() {
    let report = analyze_project(&fixture("namespace-enqueue"), None, &[]).unwrap();
    let nested = report
        .check
        .iter()
        .filter(|row| row.job.as_deref() == Some("sent-nested"))
        .collect::<Vec<_>>();
    assert_eq!(nested.len(), 2, "{nested:?}");
    assert!(nested
        .iter()
        .all(|row| row.queue_file.as_deref() == Some("src/warehouse.ts")));

    let fields = analyze_project(&fixture("member-defaults"), None, &[]).unwrap();
    let edges = fields
        .edges
        .iter()
        .map(|e| (e.from.as_str(), e.to.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        edges,
        [
            ("send.ts", "owner.ts#with-default"),
            ("send.ts", "owner.ts#without-default")
        ]
    );
    assert_eq!(
        fields
            .check
            .iter()
            .filter(|row| row.kind == "unmatched-producer")
            .count(),
        2
    );
    let missing = fields
        .check
        .iter()
        .filter(|row| row.kind == "missing-job-option")
        .map(|row| (row.job.as_deref(), row.queue_file.as_deref()))
        .collect::<Vec<_>>();
    assert_eq!(missing, [(Some("without-default"), Some("owner.ts"))]);
}

#[test]
fn uncertain_owners_warn_where_their_stable_twins_link() {
    let uncertain = analyze_project(&fixture("member-uncertain"), None, &[]).unwrap();
    let stable = analyze_project(&fixture("member-stable"), None, &[]).unwrap();
    assert_eq!(stable.producers.len(), 7);
    assert_eq!(stable.workers.len(), 9);
    assert_eq!(uncertain.producers.len(), 9, "{:?}", uncertain.producers);
    assert_eq!(uncertain.workers.len(), 10);
    assert!(
        stable.producers.iter().all(|p| p.queue_name.is_some()),
        "{:?}",
        stable.producers
    );
    assert!(
        stable.workers.iter().all(|w| w.queue_name.is_some()),
        "{:?}",
        stable.workers
    );
    assert!(
        uncertain.producers.iter().all(|p| p.queue_name.is_none()),
        "{:?}",
        uncertain.producers
    );
    assert!(uncertain.edges.is_empty(), "{:?}", uncertain.edges);
    for (message, calls, rebound, keys) in [
        (
            "dynamic or unresolved queue producer",
            6..=10,
            &[19, 23][..],
            [4, 9],
        ),
        (
            "dynamic or unresolved queue worker",
            11..=15,
            &[20][..],
            [5, 10],
        ),
    ] {
        let mut actual = uncertain
            .diagnostics
            .iter()
            .filter(|d| d.message == message)
            .map(|d| (d.file.as_str(), d.line))
            .collect::<Vec<_>>();
        actual.sort_unstable();
        let expected = calls
            .chain(rebound.iter().copied())
            .map(|line| ("src/b.ts", line))
            .chain(keys.map(|line| ("src/keys.ts", line)))
            .collect::<Vec<_>>();
        assert_eq!(actual, expected, "{:?}", uncertain.diagnostics);
        assert!(!stable.diagnostics.iter().any(|d| d.message == message));
    }
    assert!(
        uncertain.diagnostics.iter().any(
            |d| d.file == "src/keys.ts" && d.message.contains("class field or object property")
        ),
        "{:?}",
        uncertain.diagnostics
    );
    assert!(!uncertain
        .check
        .iter()
        .any(|row| row.kind == "unmatched-worker"));
}

#[test]
fn unread_owner_keeps_both_sides_unresolved() {
    use crate::common::{prepare_test_project, FactsPathRemapper};
    use no_mistakes_queue_engine::graph_build::build_report;
    use no_mistakes_queue_engine::{resolve_queue_relationships_with_resolver, EmptyTestScope};
    let mut project = prepare_test_project(&fixture("member-stable"), None, &[]).unwrap();
    let remapper = FactsPathRemapper::from_facts(&project.facts);
    assert!(project
        .facts
        .remove(&project.root.join("src/a.ts"))
        .is_some());
    let report = resolve_queue_relationships_with_resolver(
        &project.root,
        &project.facts,
        &project.resolver(),
        &remapper,
        &EmptyTestScope,
        |root, producers, workers, facts| {
            build_report(root, producers, workers, facts, &EmptyTestScope)
        },
    );
    let mut lines = report
        .diagnostics
        .iter()
        .filter(|d| d.file == "src/b.ts" && d.message.starts_with("dynamic or unresolved queue "))
        .map(|d| d.line)
        .collect::<Vec<_>>();
    lines.sort_unstable();
    assert_eq!(lines, (6..=15).collect::<Vec<_>>());
}

#[test]
fn namespace_alias_keeps_both_policy_and_producer_warnings() {
    let report = analyze_project(&fixture("member-namespace-alias"), None, &[]).unwrap();
    let mut messages = report
        .diagnostics
        .iter()
        .filter(|d| d.file == "send.ts" && d.line == 3)
        .map(|d| d.message.as_str())
        .collect::<Vec<_>>();
    messages.sort_unstable();
    assert_eq!(
        messages,
        [
            "Job options could not be judged because the receiver may be a queue from a module namespace. Import the queue by name.",
            "dynamic or unresolved queue producer",
        ]
    );
}

#[test]
fn opaque_members_keep_sends_and_known_unrelated_fields_stay_quiet() {
    let report = analyze_project(&fixture("member-opaque"), None, &[]).unwrap();
    let mut warnings = report
        .diagnostics
        .iter()
        .filter(|d| d.message == "dynamic or unresolved queue producer")
        .map(|d| (d.file.as_str(), d.line))
        .collect::<Vec<_>>();
    warnings.sort_unstable();
    let expected = (17..=23)
        .chain([26, 28, 30, 32, 33])
        .map(|line| ("src/registry.ts", line))
        .chain((3..=11).chain([15, 16]).map(|line| ("src/use.ts", line)))
        .collect::<Vec<_>>();
    assert_eq!(warnings, expected, "{:?}", report.producers);
    assert!(report.edges.is_empty(), "{:?}", report.edges);
    assert!(
        report
            .check
            .iter()
            .any(|row| row.kind == "unmatched-worker-unresolved-producers"
                && row.job.as_deref() == Some("send")),
        "{:?}",
        report.check
    );
}

#[test]
fn review_plain_members_and_packages_do_not_mask_an_unmatched_worker() {
    let report = analyze_project(&fixture("member-plain"), None, &[]).unwrap();
    assert!(report.producers.is_empty(), "{:?}", report.producers);
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    assert!(
        report
            .check
            .iter()
            .any(|f| f.kind == "unmatched-worker" && f.job.as_deref() == Some("deliver")),
        "{:?}",
        report.check
    );
}

fn unresolved_sends(name: &str) -> Vec<usize> {
    let report = analyze_project(&fixture(name), None, &[]).unwrap();
    let mut lines = report
        .diagnostics
        .iter()
        .filter(|d| d.message == "dynamic or unresolved queue producer")
        .map(|d| d.line)
        .collect::<Vec<_>>();
    lines.sort_unstable();
    lines
}

#[test]
fn review_local_members_keep_evidence_from_imported_values() {
    assert_eq!(
        unresolved_sends("member-origins"),
        [3, 5, 7, 9, 11, 13, 16, 19, 20]
    );
}

#[test]
fn review_flow_calls_need_a_replacement_before_dropping_the_send() {
    assert_eq!(unresolved_sends("member-flows"), [2, 3, 4, 6, 8, 9]);
    let report = analyze_project(&fixture("member-flows"), None, &[]).unwrap();
    assert!(
        report
            .edges
            .iter()
            .any(|e| e.from == "send.ts" && e.to == "jobs.ts#letter"),
        "{:?}",
        report.edges
    );
}

#[test]
fn review_computed_namespaces_require_all_exports_to_be_ordinary() {
    assert_eq!(unresolved_sends("member-namespaces"), [3, 4]);
}

#[test]
fn review_nested_namespace_retains_the_policy_warning() {
    let report = analyze_project(&fixture("member-namespaces"), None, &[]).unwrap();
    let lines = report
        .diagnostics
        .iter()
        .filter(|d| d.message.contains("from a module namespace"))
        .map(|d| d.line)
        .collect::<Vec<_>>();
    assert_eq!(lines, [3], "{:?}", report.diagnostics);
}

#[test]
fn review_missing_factories_and_import_only_wrappers_keep_sends_unresolved() {
    let report = analyze_project(&fixture("member-missing"), None, &[]).unwrap();
    assert!(report.edges.is_empty(), "{:?}", report.edges);
    assert!(
        report.check.iter().any(|row| {
            row.kind == "unmatched-worker-unresolved-producers"
                && row.job.as_deref() == Some("send")
        }),
        "{:?}",
        report.check
    );
    assert_eq!(
        unresolved_sends("member-missing"),
        [5, 7, 9, 11, 13, 15, 17, 26, 28, 30, 32]
    );
}

#[test]
fn review_unread_modules_keep_only_runtime_queue_candidates() {
    assert_eq!(unresolved_sends("member-unread"), [7, 9]);
}
