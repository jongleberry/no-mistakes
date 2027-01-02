use crate::common::{analyze_project, fixture};

#[test]
fn exported_factories_warn_only_for_possible_publishers() {
    let report = analyze_project(&fixture("glide-exported-publishers"), None, &[]).unwrap();
    let mut lines = report
        .producers
        .iter()
        .filter(|site| site.file.ends_with("publisher.ts") && site.queue_name.is_none())
        .map(|site| site.line)
        .collect::<Vec<_>>();
    lines.sort_unstable();
    assert_eq!(
        lines,
        [5, 6, 7, 8, 9, 10, 13, 14, 20, 21, 22, 23, 24, 25, 28],
        "{:?}",
        report.diagnostics
    );
    let warnings = report
        .diagnostics
        .iter()
        .filter(|d| {
            d.file == "src/publisher.ts" && d.message == "dynamic or unresolved queue producer"
        })
        .map(|d| d.line)
        .collect::<Vec<_>>();
    assert_eq!(warnings, lines);
    assert!(
        !report
            .check
            .iter()
            .any(|finding| finding.kind == "unmatched-worker"),
        "{:?}",
        report.check
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|diag| diag.file == "src/filters.ts"
                && diag.message == "dynamic or unresolved queue worker"),
        "{:?}",
        report.diagnostics
    );
}

#[test]
fn named_subscriber_without_a_publisher_is_unmatched() {
    let report = analyze_project(&fixture("glide-subscriber-only"), None, &[]).unwrap();
    assert_eq!(
        report
            .check
            .iter()
            .map(|finding| finding.kind.as_str())
            .collect::<Vec<_>>(),
        ["unmatched-worker"]
    );
}

#[test]
fn names_follow_the_referenced_declaration_across_scopes() {
    let report = analyze_project(&fixture("glide-lexical-names"), None, &[]).unwrap();
    let mut publishes = report
        .producers
        .iter()
        .filter(|site| site.file == "src/publisher.ts")
        .map(|site| (site.line, site.job.as_deref()))
        .collect::<Vec<_>>();
    publishes.sort();
    assert_eq!(
        publishes,
        [
            (8, Some("orders.created")),
            (11, None),
            (12, None),
            (13, None),
            (14, None),
            (16, None),
            (17, None),
            (18, None),
            (19, None),
            (25, Some("orders.inner")),
            (28, Some("orders.block")),
            (29, Some("orders.outer"))
        ]
    );
    let mut jobs = report
        .producers
        .iter()
        .filter(|site| site.file == "src/jobs.ts")
        .map(|site| (site.line, site.queue_name.as_deref(), site.job.as_deref()))
        .collect::<Vec<_>>();
    jobs.sort();
    assert_eq!(
        jobs,
        [
            (6, Some("mail"), Some("delivered")),
            (7, Some("mail"), Some("delivered")),
            (9, Some("mail"), Some("delivered")),
            (19, None, None),
            (21, None, None)
        ]
    );
    assert!(
        !report.check.iter().any(|finding| matches!(
            finding.kind.as_str(),
            "unmatched-producer" | "unmatched-worker"
        )),
        "{:?}",
        report.check
    );
    let mut workers = report
        .workers
        .iter()
        .filter(|site| site.file == "src/jobs.ts")
        .map(|site| (site.line, site.queue_name.as_deref()))
        .collect::<Vec<_>>();
    workers.sort();
    assert_eq!(
        workers,
        [(10, Some("mail")), (11, Some("mail")), (17, None)]
    );
}

#[test]
fn ordinary_queue_aliases_resolve_at_their_declaration() {
    let report = analyze_project(&fixture("glide-lexical-names"), None, &[]).unwrap();
    let mut jobs = report
        .producers
        .iter()
        .filter(|site| site.file == "src/aliases.ts")
        .map(|site| (site.line, site.job.as_deref()))
        .collect::<Vec<_>>();
    jobs.sort();
    assert_eq!(jobs, [(4, Some("ready")), (8, None)]);
}

#[test]
fn stable_variables_name_jobs_and_workers_until_written() {
    let root = fixture("stable-variable-names");
    let facts = crate::common::extract_file_with_factories(&root.join("jobs.ts"), &[]).unwrap();
    assert_eq!(
        facts.queue_defaults[0].queue_name.as_deref(),
        Some("emails")
    );
    assert_eq!(facts.job_option_sites[0].job.as_deref(), Some("send"));
    let report = analyze_project(&root, None, &[]).unwrap();
    assert!(
        report
            .check
            .iter()
            .any(|f| f.kind == "debounce-ttl" && f.job.as_deref() == Some("send")),
        "{:?}",
        report.check
    );
    let mut jobs = report
        .producers
        .iter()
        .map(|p| (p.queue_name.as_deref(), p.job.as_deref()))
        .collect::<Vec<_>>();
    jobs.sort();
    assert_eq!(
        jobs,
        [
            (None, None),
            (Some("emails"), Some("batch")),
            (Some("emails"), Some("child")),
            (Some("emails"), Some("nightly")),
            (Some("emails"), Some("send")),
            (Some("ordinary"), Some("ordinary-send"))
        ]
    );
    let worker = report.workers.iter().find(|w| w.file == "jobs.ts").unwrap();
    assert_eq!(worker.queue_name.as_deref(), Some("emails"));
    assert_eq!(worker.jobs, ["batch", "child", "nightly", "send"]);
    assert!(report
        .workers
        .iter()
        .any(|w| w.file == "changed.ts" && w.queue_name.is_none()));
}

#[test]
fn unread_factory_is_a_possible_publisher() {
    use crate::common::{prepare_test_project, FactsPathRemapper};
    use no_mistakes_queue_engine::graph_build::build_report;
    use no_mistakes_queue_engine::{resolve_queue_relationships_with_resolver, EmptyTestScope};
    let mut project =
        prepare_test_project(&fixture("glide-exported-publishers"), None, &[]).unwrap();
    let remapper = FactsPathRemapper::from_facts(&project.facts);
    // The resolver sees the factory but the source pass could not read it.
    assert!(project
        .facts
        .remove(&project.root.join("src/factories.ts"))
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
    assert!(report
        .diagnostics
        .iter()
        .any(|d| d.file == "src/publisher.ts"
            && d.line == 11
            && d.message == "dynamic or unresolved queue producer"));
}

#[test]
fn publisher_matrix() {
    let report = analyze_project(&fixture("glide-publisher-matrix"), None, &[]).unwrap();

    let warnings = report
        .diagnostics
        .iter()
        .filter(|d| d.file == "src/send.ts" && d.message == "dynamic or unresolved queue producer")
        .map(|d| d.line)
        .collect::<Vec<_>>();
    let sites = report
        .producers
        .iter()
        .filter(|s| s.file == "src/send.ts")
        .map(|s| (s.line, s.queue_name.as_deref()))
        .collect::<Vec<_>>();
    let unknown = [
        15, 16, 17, 19, 20, 21, 26, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 52, 54, 58, 60,
        63, 66, 69,
    ];
    assert_eq!(warnings, unknown, "{sites:?} {:?}", report.edges);
    for line in unknown {
        assert!(sites.contains(&(line, None)));
    }
    for (line, name) in [
        (43, "events"),
        (45, "wrapped"),
        (50, "events"),
        (51, "events"),
        (59, "events"),
        (68, "owned"),
    ] {
        assert!(sites.contains(&(line, Some(name))), "{line} {sites:?}");
    }
    assert_eq!(sites.len(), unknown.len() + 6);
    assert!(
        !report.check.iter().any(|f| f.kind == "unmatched-worker"),
        "{:?}",
        report.check
    );
    for (stream, linked) in [
        ("orders.first", true),
        ("orders.second", true),
        ("audit.third", false),
        ("audit.fourth", false),
        ("audit.fifth", true),
        ("wrapped", true),
        ("created", true),
        ("owned", true),
    ] {
        assert_eq!(
            report
                .edges
                .iter()
                .any(|e| e.from.contains(stream) && e.to.ends_with(".ts")),
            linked,
            "{stream} {:?}",
            report.edges
        );
    }
}

#[test]
fn review_imports_two_star_subscriber() {
    let report = analyze_project(&fixture("glide-review-stars"), None, &[]).unwrap();
    assert!(report.check.is_empty(), "{:?}", report.check);
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    assert_eq!(report.workers[0].jobs, ["created"]);
    assert!(report
        .edges
        .iter()
        .any(|edge| edge.from.ends_with("#created") && edge.to == "src/subscriber.ts"));
}

fn imports() -> no_mistakes_queue_engine::graph_model::ProjectReport {
    analyze_project(&fixture("glide-constructor-imports"), None, &[]).unwrap()
}

#[test]
fn review_imports_streams_and_workers() {
    let report = imports();
    let workers = report
        .workers
        .iter()
        .filter(|w| w.queue_name.as_deref() == Some("orders"))
        .collect::<Vec<_>>();
    assert_eq!(workers.len(), 2, "{workers:?}");
    assert!(workers.iter().all(|w| w.jobs == ["sent"]));
    assert!(report
        .edges
        .iter()
        .any(|edge| edge.from.ends_with("#sent") && edge.to == "src/streams.ts"));
}

#[test]
fn review_imports_class_constructor_and_subclass() {
    let report = imports();
    assert!(
        report
            .edges
            .iter()
            .any(|edge| edge.from.ends_with("#updated") && edge.to == "src/fields.ts"),
        "{:?}",
        report.edges
    );
}

#[test]
fn review_imports_commonjs() {
    let report = imports();
    assert!(
        report
            .edges
            .iter()
            .any(|edge| edge.from.ends_with("#called") && edge.to == "src/common.ts"),
        "{:?}",
        report.edges
    );
}

#[test]
fn review_imports_mixed_options() {
    let report = imports();
    assert!(!report
        .edges
        .iter()
        .any(|edge| edge.from.ends_with("#first")));
    assert!(report.diagnostics.iter().any(|d| d.file == "src/mixed.ts"
        && d.line == 4
        && d.message == "dynamic or unresolved queue worker"));
}

#[test]
fn review_imports_nested_callback() {
    let project =
        crate::common::prepare_test_project(&fixture("glide-constructor-imports"), None, &[])
            .unwrap();
    let file = &project.facts[&project.root.join("src/nested.ts")];
    assert_eq!(file.producers[0].worker_index, Some(0));
    assert_eq!(file.workers[0].sweep_calls.len(), 1);
    assert!(file.workers[0].jobs.is_empty());
}

#[test]
fn review_imports_ambiguous_and_unreadable_workers() {
    let report = imports();
    let mut lines = report
        .workers
        .iter()
        .filter(|w| w.file == "src/unknown.ts" && w.jobs == ["handled"])
        .map(|w| w.line)
        .collect::<Vec<_>>();
    lines.sort_unstable();
    assert_eq!(lines, [7, 8, 9]);
    for line in lines {
        assert!(report.diagnostics.iter().any(|d| d.file == "src/unknown.ts"
            && d.line == line
            && d.message == "dynamic or unresolved queue worker"));
    }
    assert!(
        !report.check.iter().any(|f| f.file == "src/unknown.ts"),
        "{:?}",
        report.check
    );
    assert!(!report.edges.iter().any(|e| e.to == "src/unknown.ts"));
}

#[test]
fn review_imports_ambiguous_values_and_missing_alias() {
    let report = imports();
    let lines = report
        .diagnostics
        .iter()
        .filter(|d| {
            d.file == "src/unknown.ts" && d.message == "dynamic or unresolved queue producer"
        })
        .map(|d| d.line)
        .collect::<Vec<_>>();
    assert_eq!(lines, [10, 11, 12, 15]);
}

#[test]
fn review_imports_typed_receivers() {
    let report = imports();
    let lines = report
        .diagnostics
        .iter()
        .filter(|d| d.file == "src/typed.ts" && d.message == "dynamic or unresolved queue producer")
        .map(|d| d.line)
        .collect::<Vec<_>>();
    assert_eq!(lines, [5, 10, 13]);
    assert!(!report
        .producers
        .iter()
        .any(|p| p.job.as_deref() == Some("unrelated")));
}

#[test]
fn review_imports_inline_default_stream() {
    let report = imports();
    assert!(
        report
            .edges
            .iter()
            .any(|edge| edge.from.ends_with("#defaulted") && edge.to == "src/receiver.ts"),
        "{:?}",
        report.edges
    );
}

#[test]
fn review_imports_forwarded_barrel_constructor() {
    let report = imports();
    assert!(report
        .edges
        .iter()
        .any(|edge| edge.from.ends_with("#accepted") && edge.to == "src/call.ts"));
}

#[test]
fn review_imports_cyclic_barrel() {
    let report = imports();
    let lines = report
        .diagnostics
        .iter()
        .filter(|d| {
            d.file == "src/unresolved.ts" && d.message.starts_with("dynamic or unresolved queue")
        })
        .map(|d| d.line)
        .collect::<Vec<_>>();
    assert_eq!(lines, [2, 3, 4]);
}

#[test]
fn final_broadcast_returns() {
    let report = analyze_project(&fixture("glide-final-returns"), None, &[]).unwrap();
    let warnings = &report.diagnostics;
    assert!(!warnings.iter().any(|d| d.file == "src/calendar.js"));
    let mut lines = report.producers.iter().map(|p| p.line).collect::<Vec<_>>();
    lines.sort_unstable();
    assert_eq!(lines, [5, 6, 7, 8]);
    assert_eq!(
        report
            .diagnostics
            .iter()
            .filter(|d| d.file == "src/publisher.ts"
                && d.message == "dynamic or unresolved queue producer")
            .count(),
        4
    );
    assert!(!report.check.iter().any(|f| f.kind == "unmatched-worker"));
}

#[test]
fn final_broadcast_arms() {
    let report = analyze_project(&fixture("glide-final-arms"), None, &[]).unwrap();
    for (job, target) in [
        ("#a", "src/a.ts"),
        ("#b", "src/b.ts"),
        ("#other", "src/workers.ts"),
        ("#extra", "src/workers.ts"),
    ] {
        assert!(
            report
                .edges
                .iter()
                .any(|e| e.from.ends_with(job) && e.to == target),
            "{:?} {:?}",
            report.edges,
            report.workers
        );
    }
}

#[test]
fn final_broadcast_unknown() {
    let report = analyze_project(&fixture("glide-final-unknown"), None, &[]).unwrap();
    assert!(
        report
            .edges
            .iter()
            .any(|e| e.from.ends_with("#work") && e.to == "src/caller.ts"),
        "{:?} {:?}",
        report.edges,
        report.diagnostics
    );
}
