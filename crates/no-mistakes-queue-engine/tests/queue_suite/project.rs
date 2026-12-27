use super::common::{
    analyze_project, extract_file_with_factories, fixture, prepare_test_project, FactsPathRemapper,
};
use no_mistakes_queue_engine::extract_model::{FileFacts, ProducerBinding};
use no_mistakes_queue_engine::graph_build::build_report;
use no_mistakes_queue_engine::graph_model::{diagnostics, ProjectReport};
use no_mistakes_queue_engine::{
    resolve_queue_relationships_with_resolver, EdgeKind, EmptyTestScope, QueueSide,
    TestScopeMatcher,
};
use std::collections::HashMap;
use std::path::Path;

#[test]
fn flow_producer_edges_are_supported() {
    let report = analyze_project(&fixture("flow"), None, &[]).unwrap();
    assert_eq!(report.check, vec![]);
    assert!(report
        .edges
        .iter()
        .any(|edge| edge.from == "flow.ts" && edge.to == "flow.ts#resize"));
    assert!(report.producers.iter().any(|producer| {
        producer.job.as_deref() == Some("resize") && producer.raw_job.as_deref() == Some("JOB")
    }));
}

#[test]
fn tsconfig_paths_resolve_queue_imports() {
    let root = fixture("tsconfig-paths");
    let report = analyze_project(&root, Some(&root.join("tsconfig.json")), &[]).unwrap();
    assert_eq!(report.check, vec![]);
    assert!(report
        .producers
        .iter()
        .any(|producer| producer.queue_name.as_deref() == Some("email-paths")));
}

#[test]
fn add_bulk_and_wildcard_worker_are_supported() {
    let report = analyze_project(&fixture("bulk"), None, &[]).unwrap();
    assert_eq!(report.check, vec![]);
    assert_eq!(report.jobs.len(), 2);
    assert!(report.workers.iter().any(|worker| worker.wildcard));
}

fn analyze_with_scope<S: TestScopeMatcher>(root: &Path, scope: &S) -> ProjectReport {
    let prepared = prepare_test_project(root, None, &[]).unwrap();
    let resolver = prepared.resolver();
    let remapper = FactsPathRemapper::from_facts(&prepared.facts);
    resolve_queue_relationships_with_resolver(
        &prepared.root,
        &prepared.facts,
        &resolver,
        &remapper,
        scope,
        |root, producers, workers, facts| build_report(root, producers, workers, facts, scope),
    )
}

struct NoWorkerFiles;

impl TestScopeMatcher for NoWorkerFiles {
    fn is_match(&self, _root: &Path, _path: &Path) -> bool {
        false
    }

    fn in_queue_scope(&self, side: QueueSide, _file: &str) -> bool {
        side == QueueSide::Enqueues
    }
}

#[test]
fn wildcard_workers_emit_edges_only_when_dispatch_is_known_unfiltered() {
    let report = analyze_project(&fixture("wildcard-worker-edges"), None, &[]).unwrap();
    assert_eq!(report.check, vec![]);
    let worker_edges = |job: &str| {
        report
            .edges
            .iter()
            .filter(|edge| {
                edge.from == format!("queues.ts#{job}")
                    && edge.to == "workers.ts"
                    && edge.kind == EdgeKind::QueueWorker
            })
            .count()
    };
    for job in ["first-job", "second-job", "known-job"] {
        assert_eq!(worker_edges(job), 1, "{job}: {:?}", report.edges);
    }
    for job in ["fallback-job", "missing-job"] {
        assert_eq!(worker_edges(job), 0, "{job}: {:?}", report.edges);
    }
    assert!(report
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.message
            == "cannot determine job dispatch in queue worker processor"));
    assert!(report
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.message == "cannot determine queue processor path"));
}

#[test]
fn an_out_of_scope_wildcard_worker_does_not_emit_a_worker_edge() {
    let root = fixture("wildcard-worker-edges");
    let report = analyze_with_scope(&root, &NoWorkerFiles);
    assert!(!report
        .edges
        .iter()
        .any(|edge| edge.kind == EdgeKind::QueueWorker));
}

#[test]
fn unmatched_static_producer_and_worker_are_check_findings() {
    let report = analyze_project(&fixture("unmatched"), None, &[]).unwrap();
    assert!(report
        .check
        .iter()
        .any(|finding| finding.kind == "unmatched-producer"));
    assert!(report
        .check
        .iter()
        .any(|finding| finding.kind == "unmatched-worker"));
}

#[test]
fn filters_limit_discovered_sources() {
    let report = analyze_project(&fixture("basic"), None, &["enqueue.ts".to_string()]).unwrap();
    assert!(report.edges.is_empty());
    assert!(report
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.message.contains("producer")));
}

#[test]
fn alternate_syntaxes_and_dynamic_sites_are_recorded() {
    let root = fixture("syntax");
    let report = analyze_project(&root, None, &[]).unwrap();
    assert!(report
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.message.contains("producer")));
    assert!(report
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.message.contains("worker")));
    assert!(report
        .workers
        .iter()
        .any(|worker| worker.file == "worker.ts" && worker.processor_file.is_none()));
    assert!(report
        .producers
        .iter()
        .any(|producer| producer.raw_job.as_deref() == Some("JOB")));
    assert!(report
        .producers
        .iter()
        .any(|producer| producer.raw_job.as_deref() == Some("DYNAMIC_JOB")));
}

#[test]
fn diagnostics_include_parser_warnings_from_facts() {
    let root = fixture("basic");
    let path = root.join("enqueue.ts");
    let mut facts = FileFacts::default();
    facts.diagnostics.push((7, "synthetic warning".to_string()));
    let diagnostics = diagnostics(
        &root,
        &HashMap::from([(path, facts)]),
        &[],
        &[],
        &EmptyTestScope,
    );
    assert_eq!(diagnostics[0].line, 7);
    assert_eq!(diagnostics[0].message, "synthetic warning");
}

#[test]
fn custom_factory_extraction_detects_queue_export() {
    let root = fixture("custom-factory");
    let queue_file = root.join("queues/notifications.ts");
    let factory_names = vec!["createQueue".to_string()];
    let facts = extract_file_with_factories(&queue_file, &factory_names).unwrap();
    assert_eq!(
        facts.queue_exports.get("notificationsQueue"),
        Some(&"notifications".to_string()),
        "should detect notificationsQueue as a queue binding"
    );
}

#[test]
fn custom_factory_send_notification_has_producer_sites() {
    let root = fixture("custom-factory");
    let send_file = root.join("producers/send-notification.ts");
    let facts = extract_file_with_factories(&send_file, &[]).unwrap();
    assert!(
        !facts.producers.is_empty(),
        "should detect notificationsQueue.add() as producer"
    );
    assert!(matches!(
        &facts.producers[0].binding,
        ProducerBinding::Named(name) if name == "notificationsQueue"
    ));
}

#[test]
fn custom_factory_from_v2_config_detected_as_queue_definition() {
    let root = fixture("custom-factory");
    let report = analyze_project(&root, None, &[]).unwrap();
    assert!(
        report.edges.iter().any(|edge| {
            edge.from.contains("send-notification") && edge.to.contains("notifications")
        }),
        "producer should connect to notifications queue, edges: {:?}",
        report.edges
    );
}

#[test]
fn worker_dispatch_reads_distinguish_observations_from_escapes() {
    let report = analyze_project(&fixture("worker-dispatch-reads"), None, &[]).unwrap();
    assert!(report.check.is_empty(), "{:?}", report.check);
    let mut edges = report
        .edges
        .iter()
        .filter(|edge| edge.kind == EdgeKind::QueueWorker)
        .map(|edge| (edge.from.as_str(), edge.to.as_str()))
        .collect::<Vec<_>>();
    edges.sort_unstable();
    let mut expected = vec![
        ("queues.ts#a", "branch.ts"),
        ("queues.ts#a", "mixed.ts"),
        ("queues.ts#a", "unknown.ts"),
    ];
    for file in [
        "data.ts",
        "log.ts",
        "logging.ts",
        "ordinary.ts",
        "returned.ts",
    ] {
        expected.extend([("queues.ts#a", file), ("queues.ts#b", file)]);
    }
    expected.sort_unstable();
    assert_eq!(edges, expected);

    let path = "cannot determine queue processor path";
    let dispatch = "cannot determine job dispatch in queue worker processor";
    let mut warnings = report
        .diagnostics
        .iter()
        .map(|note| (note.file.as_str(), note.line, note.message.as_str()))
        .collect::<Vec<_>>();
    warnings.sort_unstable();
    let mut expected = vec![
        ("classes.ts", 3, dispatch),
        ("destructure.ts", 3, dispatch),
        ("factory.ts", 3, dispatch),
        ("factory.ts", 4, path),
        ("forward.ts", 3, dispatch),
        ("local.ts", 4, dispatch),
        ("mixed.ts", 3, dispatch),
        ("modules.ts", 6, dispatch),
        ("named.ts", 6, dispatch),
        ("unknown.ts", 14, path),
        ("unknown.ts", 15, dispatch),
        ("unknown.ts", 18, dispatch),
        ("unknown.ts", 22, dispatch),
        ("wrapped.ts", 3, path),
    ];
    expected.extend((3..=10).map(|line| ("unknown.ts", line, dispatch)));
    expected.sort_unstable();
    assert_eq!(warnings, expected);
}

const DISPATCH_ABSTENTION: &str =
    "unmatched-producer was not judged because queue worker dispatch is uncertain";

#[test]
fn nested_job_escapes_warn_without_erasing_literal_edges() {
    let report = analyze_project(&fixture("nested-job-escape"), None, &[]).unwrap();
    let mut edges = report
        .edges
        .iter()
        .filter(|edge| edge.kind == EdgeKind::QueueWorker)
        .map(|edge| (edge.from.as_str(), edge.to.as_str()))
        .collect::<Vec<_>>();
    edges.sort_unstable();
    let files = [
        "arrow.ts",
        "expression.ts",
        "helper.ts",
        "inline-arrow.ts",
        "inline-expression.ts",
        "inline-helper.ts",
        "local-arrow.ts",
        "local-expression.ts",
        "local-helper.ts",
    ];
    assert_eq!(edges, files.map(|file| ("queues.ts#a", file)));

    let mut warnings = report
        .diagnostics
        .iter()
        .map(|note| (note.file.as_str(), note.message.as_str()))
        .collect::<Vec<_>>();
    warnings.sort_unstable();
    let dispatch = "cannot determine job dispatch in queue worker processor";
    let mut expected = files.map(|file| (file, dispatch)).to_vec();
    expected[..3].fill(("imports.ts", dispatch));
    expected.extend([("wrappers.ts", "cannot determine queue processor path"); 2]);
    let abstentions: Vec<_> = expected
        .iter()
        .map(|(file, _)| (*file, DISPATCH_ABSTENTION))
        .collect();
    expected.extend(abstentions);
    expected.sort_unstable();
    assert_eq!(warnings, expected);
}

#[test]
fn identity_wrapper_preserves_the_returned_processors_literal_edge() {
    let report = analyze_project(&fixture("factory-detectors"), None, &[]).unwrap();
    assert!(report.edges.iter().any(|edge| {
        edge.kind == EdgeKind::QueueWorker
            && edge.from == "queues.mts#p3"
            && edge.to == "workers/wrapped-processor.mts"
    }));
}

#[test]
fn wrapped_callbacks_keep_literal_links_without_implying_queue_wide_dispatch() {
    for wrapper in [
        "package", "file", "identity", "forward", "unused", "nested", "extra",
    ] {
        for body in ["switch", "condition", "plain"] {
            let case = format!("wrapped-{wrapper}-{body}");
            let report = analyze_project(&fixture(&case), None, &[]).unwrap();
            let mut links = report
                .edges
                .iter()
                .filter(|edge| edge.kind == EdgeKind::QueueWorker)
                .map(|edge| (edge.from.as_str(), edge.to.as_str()))
                .collect::<Vec<_>>();
            links.sort_unstable();
            let email = ("queues.ts#send-email", "worker.ts");
            let invoice = ("queues.ts#send-invoice", "worker.ts");
            let filtered = wrapper != "unused" && body != "plain";
            let expected = if filtered {
                vec![email]
            } else if wrapper == "identity" {
                vec![email, invoice]
            } else {
                vec![]
            };
            assert_eq!(links, expected, "{case}");
            let findings = report
                .check
                .iter()
                .map(|item| (item.kind.as_str(), item.job.as_deref()))
                .collect::<Vec<_>>();
            let expected = if filtered {
                vec![("unmatched-producer", Some("send-invoice"))]
            } else {
                vec![]
            };
            assert_eq!(findings, expected, "{case}");
            let warnings = report
                .diagnostics
                .iter()
                .map(|note| note.message.as_str())
                .collect::<Vec<_>>();
            let expected = if wrapper == "identity" {
                vec![]
            } else if filtered {
                vec!["cannot determine queue processor path"]
            } else {
                vec!["cannot determine queue processor path", DISPATCH_ABSTENTION]
            };
            assert_eq!(warnings, expected, "{case}");
        }
    }
}

#[test]
fn excluded_uncertain_worker_warns_at_unproven_producer_only() {
    let report = analyze_with_scope(&fixture("dispatch-scope"), &NoWorkerFiles);
    assert!(report.check.is_empty());
    assert!(report.workers.is_empty());
    let warnings: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|note| note.message.contains("not judged"))
        .map(|note| (note.file.as_str(), note.line))
        .collect();
    assert_eq!(warnings, [("producer.ts", 5)]);
}

#[test]
fn uncertain_test_worker_warns_at_the_production_producer() {
    struct TestWorker;
    impl TestScopeMatcher for TestWorker {
        fn is_match(&self, _root: &Path, path: &Path) -> bool {
            path.ends_with("worker.test.mts")
        }
    }
    let report = analyze_with_scope(&fixture("dispatch-test-worker"), &TestWorker);
    assert!(report.check.is_empty());
    assert!(report
        .diagnostics
        .iter()
        .any(|d| d.file == "src/producer.mts" && d.line == 5 && d.message.contains("not judged")));
}
