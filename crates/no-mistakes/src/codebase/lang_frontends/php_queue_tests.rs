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
        extract_laravel_dispatches(source, &super::super::php_use_bindings(source)),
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
fn laravel_queue_identities_prefer_qualified_names() {
    assert_eq!(
        laravel_queue_identities(&["SendMail".into()]),
        vec!["SendMail".to_string()]
    );
    assert_eq!(
        laravel_queue_identities(&["App.Jobs.SendMail".into(), "Other".into()]),
        vec!["App.Jobs.SendMail".to_string()]
    );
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
    let symbols = crate::codebase::lang_frontends::correspondence_symbols::php(source);
    assert_eq!(messenger_jobs(symbols.as_ref()), ["App.Message.Ping"]);
    let workers = extract_messenger_workers(source);
    assert!(workers.iter().any(|name| name == "PingHandler"));
    assert!(workers.iter().any(|name| name == "OtherHandler"));
    assert!(php_should_queue_re().is_match("class Job implements ShouldQueue {}"));
}

#[test]
fn laravel_dispatch_in_the_job_namespace_has_one_producer() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-queues-lang/laravel-job-identity");
    let report = crate::queue::analyze_project(&root, None, &[]).unwrap();
    assert_eq!(report.producers.len(), 1);
    assert_eq!(
        report.producers[0].raw_job.as_deref(),
        Some("App.Jobs.Work")
    );
    assert_eq!(report.edges.len(), 2);
}
