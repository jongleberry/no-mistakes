use super::*;

#[test]
fn php_requires_strip_to_file_stems() {
    let names = extract_php_requires(
        r#"require 'jobs/SendMail.php'; include_once(__DIR__ . '/Worker.php'); require_once 'dir/';"#,
    );
    assert!(names.contains(&"SendMail".to_string()));
    assert!(names.contains(&"Worker".to_string()));
}

#[test]
fn laravel_dispatches_resolve_aliases_and_namespaces() {
    let source = include_str!(
        "../../../../../fixtures/server-queues-lang/laravel-job-identity/src/aliases.php"
    );
    assert_eq!(
        laravel_jobs(
            crate::codebase::lang_frontends::test_support::php_symbols_from_source(source).as_ref(),
        ),
        [
            "App.Jobs.InnerJob",
            "App.Jobs.OuterJob",
            "App.Jobs.SendMail",
            "App.Ledger.Refresh",
            "App.Mail.SendMail",
            "App.Tasks.Index",
            "App.Tasks.Record",
            "GlobalJob",
            "RootJob"
        ]
    );
}

#[test]
fn laravel_dispatch_distinguishes_after_commit_jobs_from_events() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-queues-lang/laravel-dispatch");
    let report = crate::queue::analyze_project(&root, None, &[]).unwrap();
    assert_eq!(
        report
            .producers
            .iter()
            .map(|site| site.raw_job.as_deref())
            .collect::<Vec<_>>(),
        [Some("Demo.Archive"), Some("Flush")]
    );
    assert_eq!(report.workers.len(), 2);
    assert_eq!(report.edges.len(), 4);
    assert!(report.check.is_empty());
}

#[test]
fn messenger_extractors_cover_dispatch_handler_and_invoke_shapes() {
    let source = r#"
        <?php
        dispatch(new App\Message\Ping());
        #[AsMessageHandler]
        final class PingHandler {}
        class OtherHandler implements MessageHandlerInterface {}
        function __invoke(Ping $message) {}
        "#;
    let symbols = crate::codebase::lang_frontends::test_support::php_symbols_from_source(source);
    assert_eq!(messenger_jobs(symbols.as_ref()), ["App.Message.Ping"]);
    let workers = extract_messenger_workers(source);
    assert!(workers.iter().any(|name| name == "PingHandler"));
    assert!(workers.iter().any(|name| name == "OtherHandler"));
}

#[test]
fn laravel_dispatch_in_the_job_namespace_has_one_producer() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-queues-lang/laravel-job-identity");
    let report = crate::queue::analyze_project(&root, None, &[]).unwrap();
    assert_eq!(report.producers.len(), 1);
    assert_eq!(report.workers.len(), 1);
    assert_eq!(
        report.producers[0].raw_job.as_deref(),
        Some("App.Jobs.Work")
    );
    assert_eq!(report.edges.len(), 2);
}

#[test]
fn laravel_dispatch_keeps_unresolved_and_same_named_bus_producers() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-queues-lang/laravel-dispatch-controls");
    let report = crate::queue::analyze_project(&root, None, &[]).unwrap();
    assert_eq!(
        report
            .producers
            .iter()
            .map(|site| site.raw_job.as_deref())
            .collect::<Vec<_>>(),
        [Some("Tasks.Missing"), Some("Tasks.Ping")]
    );
    assert_eq!(report.check.len(), 2);
    assert!(report.edges.is_empty());
}

#[test]
fn laravel_dispatches_use_the_nearest_named_class_without_guessing_subclasses() {
    let source = include_str!(
        "../../../../../fixtures/server-queues-lang/laravel-self-dispatch/src/Inheritance.php"
    );
    let symbols =
        crate::codebase::lang_frontends::test_support::php_symbols_from_source(source).unwrap();
    assert_eq!(
        laravel_jobs(Some(&symbols)),
        ["Demo.Jobs.FirstBatch", "Demo.Jobs.LastBatch"]
    );
    assert!(symbols.php_imports.contains("demo.base.template"));
    assert_eq!(symbols.php_classes[0].parent, "demo.base.template");
}

#[test]
fn laravel_self_dispatch_connects_both_queue_edges() {
    use crate::queue::EdgeKind;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-queues-lang/laravel-self-dispatch");
    let report = crate::queue::analyze_project(&root, None, &[]).unwrap();
    assert!(report.check.is_empty(), "{:?}", report.check);
    assert_eq!(report.producers.len(), 1);
    assert_eq!(
        report.producers[0].raw_job.as_deref(),
        Some("Demo.Jobs.Batch")
    );
    assert_eq!(report.edges.len(), 2);
    let enqueue = report
        .edges
        .iter()
        .find(|e| e.kind == EdgeKind::QueueEnqueue)
        .unwrap();
    let worker = report
        .edges
        .iter()
        .find(|e| e.kind == EdgeKind::QueueWorker)
        .unwrap();
    assert_eq!(enqueue.from, "src/Batch.php");
    assert_eq!(enqueue.to, worker.from);
    assert_eq!(worker.to, enqueue.from);
}

#[test]
fn laravel_dispatch_syntax_tree_matching() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-queues-lang/laravel-dispatch-syntax");
    let report = crate::queue::analyze_project(&root, None, &[]).unwrap();
    assert_eq!(
        report
            .producers
            .iter()
            .map(|site| site.raw_job.as_deref())
            .collect::<Vec<_>>(),
        [Some("Demo.Jobs.SpacedJob"), Some("Demo.Jobs.UpperJob")]
    );
    assert_eq!(report.workers.len(), 1);
    assert!(report.edges.is_empty());
    let mut findings: Vec<_> = report
        .check
        .iter()
        .map(|f| (f.kind.as_str(), f.job.as_deref()))
        .collect();
    findings.sort();
    assert_eq!(
        findings,
        [
            ("unmatched-producer", Some("Demo.Jobs.SpacedJob")),
            ("unmatched-producer", Some("Demo.Jobs.UpperJob")),
            ("unmatched-worker", Some("Demo.Jobs.QuotedJob")),
        ]
    );
}
