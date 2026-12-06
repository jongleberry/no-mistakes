use super::common::{analyze_project, extract_file_with_factories, fixture};
use no_mistakes_rules_queues::extract_model::{FileFacts, ProducerBinding};
use no_mistakes_rules_queues::graph_model::diagnostics;
use no_mistakes_rules_queues::EmptyTestScope;
use std::collections::HashMap;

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
