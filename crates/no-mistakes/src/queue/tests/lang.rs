use crate::queue::{analyze_project, EdgeKind};
use std::path::PathBuf;

fn lang_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/lang-frontends")
        .join(name)
}

fn ts_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop")
        .join(name)
        .join("fixture")
}

#[test]
fn language_packages_do_not_change_typescript_queue_edges() {
    let off = analyze_project(&ts_fixture("basic"), None, &[]).unwrap();
    let on = analyze_project(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/server-queues-lang/queue-ts-with-lang"),
        None,
        &[],
    )
    .unwrap();
    assert_eq!(off.edges, on.edges);
    assert_eq!(off.producers, on.producers);
    assert_eq!(off.workers, on.workers);
}

#[test]
fn celery_fixture_projects_queue_edges() {
    let report = analyze_project(&lang_fixture("python-celery-django"), None, &[]).unwrap();
    assert!(report
        .edges
        .iter()
        .any(|edge| edge.kind == EdgeKind::QueueEnqueue));
    assert!(report
        .edges
        .iter()
        .any(|edge| edge.kind == EdgeKind::QueueWorker));
}

#[test]
fn celery_filter_excludes_enqueue_file() {
    let report = analyze_project(
        &lang_fixture("python-celery-django"),
        None,
        &["app/tasks.py".into()],
    )
    .unwrap();
    assert!(report
        .edges
        .iter()
        .all(|edge| edge.kind != EdgeKind::QueueEnqueue || !edge.from.ends_with("enqueue.py")));
}

#[test]
fn kafka_filter_skips_unselected_topic_files() {
    let report =
        analyze_project(&lang_fixture("kafka-topics"), None, &["producer.py".into()]).unwrap();
    assert!(report.edges.is_empty());
}

#[test]
fn kafka_fixture_projects_topic_edges() {
    let report = analyze_project(&lang_fixture("kafka-topics"), None, &[]).unwrap();
    assert!(report
        .edges
        .iter()
        .any(|edge| edge.kind == EdgeKind::QueueEnqueue));
}

#[test]
fn symfony_event_dispatch_is_not_a_messenger_producer() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-queues-lang/symfony-event-dispatch");
    let report = analyze_project(&root, None, &[]).unwrap();
    let mut jobs: Vec<_> = report
        .producers
        .iter()
        .map(|producer| producer.raw_job.as_deref().unwrap())
        .collect();
    jobs.sort_unstable();
    assert_eq!(
        jobs,
        [
            "AfterHeaders",
            "Commented",
            "DirectJob",
            "Embedded",
            "LocalJob",
            "MixedJob",
            "PreparedJob",
            "Work",
        ]
    );
    assert_eq!(report.edges.len(), 2);
}

#[test]
fn symfony_fixture_projects_messenger_edges() {
    let report = analyze_project(&lang_fixture("php-symfony"), None, &[]).unwrap();
    assert!(report
        .edges
        .iter()
        .any(|edge| edge.kind == EdgeKind::QueueEnqueue || edge.kind == EdgeKind::QueueWorker));
}

#[test]
fn rails_sidekiq_fixture_projects_queue_edges() {
    let report = analyze_project(&lang_fixture("rails-sidekiq"), None, &[]).unwrap();
    assert!(report
        .edges
        .iter()
        .any(|edge| edge.kind == EdgeKind::QueueEnqueue));
    assert!(report
        .edges
        .iter()
        .any(|edge| edge.kind == EdgeKind::QueueWorker));
}

#[test]
fn sidekiq_iterable_and_inherited_workers_keep_their_own_classes() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-queues-lang/rails-worker-subclasses");
    let report = analyze_project(&root, None, &[]).unwrap();
    assert_eq!(report.edges.len(), 8);
    for (job, file) in [
        ("Sweep", "sweep"),
        ("Archive::Base", "archive/base"),
        ("Archive::Rotate", "archive/rotate"),
        ("Archive::Compact", "archive/compact"),
    ] {
        assert!(
            report.edges.iter().any(|edge| {
                edge.from == format!("default#{job}") && edge.to == format!("app/workers/{file}.rb")
            }),
            "{job}"
        );
    }
}

#[test]
fn symfony_handlers_match_only_their_messages() {
    for case in [
        "dispatch",
        "parameter",
        "plain",
        "interface",
        "attribute",
        "alias",
        "opaque",
        "string",
        "multiple",
        "qualified",
        "method",
        "named-method",
        "method-pair",
        "named-override",
        "unknown-method",
        "missing-method",
        "trait",
        "trait-implicit",
        "trait-named",
        "trait-attribute",
        "trait-alias",
        "parent-named",
        "parent-invoke",
        "external-handles",
        "conditional",
        "implements",
        "extends",
        "constant",
        "inherited",
        "envelope",
        "wrap",
        "local",
        "local-envelope",
        "case",
        "anonymous",
        "enum",
        "trait-precedence",
    ] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/server-queues-lang")
            .join(format!("symfony-{case}"));
        let report = analyze_project(&root, None, &[]).unwrap();
        if case == "local-envelope" {
            assert_eq!(report.producers.len(), 2);
            assert!(report.diagnostics.is_empty());
        }
        let findings: Vec<_> = report
            .check
            .iter()
            .map(|finding| (finding.kind.as_str(), finding.job.as_deref()))
            .collect();
        assert_eq!(
            findings,
            [("unmatched-producer", Some("App.Missing"))],
            "{case}"
        );
        assert_eq!(
            report.workers.len(),
            match case {
                "multiple" | "method-pair" => 2,
                "missing-method" => 0,
                _ => 1,
            },
            "{case}"
        );
    }
}

#[test]
fn symfony_opaque_messages_abstain_only_on_the_opposite_side() {
    for case in [
        "opaque-dispatch",
        "reassigned",
        "opaque-handler",
        "typed-opaque-handler",
        "opaque-selector",
    ] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/server-queues-lang")
            .join(format!("symfony-{case}"));
        let report = analyze_project(&root, None, &[]).unwrap();
        let notes = report
            .diagnostics
            .iter()
            .filter(|note| note.kind == crate::queue::DiagnosticKind::MessengerGap)
            .count();
        assert_eq!(notes, 1, "{case}");
        if matches!(
            case,
            "opaque-handler" | "typed-opaque-handler" | "opaque-selector"
        ) {
            assert!(report.workers.is_empty());
            assert!(report.check.is_empty());
        } else {
            assert_eq!(report.check.len(), 1, "{case}");
            assert_eq!(report.check[0].job.as_deref(), Some("App.Missing"));
        }
    }
}

#[test]
fn symfony_uncertain_bindings_and_factory_results_are_unknown() {
    for (case, count) in [("factory", 4), ("bindings", 9)] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/server-queues-lang")
            .join(format!("symfony-{case}"));
        let report = analyze_project(&root, None, &[]).unwrap();
        assert!(
            report.producers.is_empty(),
            "{case}: {:?}",
            report.producers
        );
        assert!(report.check.is_empty(), "{case}: {:?}", report.check);
        assert_eq!(report.diagnostics.len(), count, "{case}");
        assert!(report
            .diagnostics
            .iter()
            .all(|d| d.message.contains("unmatched-worker")));
    }
}

#[test]
fn symfony_event_receivers_leave_unmatched_workers_visible() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-queues-lang/symfony-receivers");
    let report = analyze_project(&root, None, &[]).unwrap();
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let findings: Vec<_> = report
        .check
        .iter()
        .map(|f| (f.kind.as_str(), f.job.as_deref()))
        .collect();
    assert_eq!(
        findings,
        [
            ("unmatched-producer", Some("App.TypedJob")),
            ("unmatched-producer", Some("App.UntypedJob")),
            ("unmatched-worker", Some("App.Work")),
        ]
    );
}
