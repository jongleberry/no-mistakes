use super::{findings, producer_supports_ordering};
use crate::boundary::EmptyTestScope;
use crate::extract_model::{
    EnqueuePriority, OrderingKey, ProducerBinding, ProducerSite, QueueLibrary, SweepCall,
    WorkerSite,
};
use crate::graph_model::{InternalProducer, InternalWorker};
use crate::types::{DiagnosticKind, JobKey, QueueKey};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

fn base_producer(library: Option<QueueLibrary>) -> InternalProducer {
    InternalProducer {
        site: ProducerSite {
            file: PathBuf::from("producer.ts"),
            line: 1,
            binding: ProducerBinding::Unknown,
            job: None,
            job_import: None,
            raw_job: None,
            worker_index: None,
            ordering_key: None,
            possible: false,
            job_possible: false,
            scheduler_start: None,
            dedup_case: None,
            self_dedup: false,
            glide_only: false,
            priority: EnqueuePriority::Unprioritized,
        },
        queue: None,
        library,
    }
}

#[test]
fn only_proven_bullmq_producers_skip_ordering_lanes() {
    assert!(!producer_supports_ordering(&base_producer(Some(
        QueueLibrary::BullMq
    ))));
    assert!(producer_supports_ordering(&base_producer(Some(
        QueueLibrary::GlideMq
    ))));
    assert!(producer_supports_ordering(&base_producer(None)));
}

fn producer(root: &Path, job: &str, key: &str, line: usize) -> InternalProducer {
    let mut producer = base_producer(None);
    producer.site.file = root.join(format!("{job}.producer.ts"));
    producer.site.line = line;
    producer.site.job = Some(job.to_string());
    producer.site.ordering_key = Some(OrderingKey::Static(key.to_string()));
    producer
}

fn worker_with_sweep(root: &Path, queue: &QueueKey, job: &str, sweep: SweepCall) -> InternalWorker {
    InternalWorker {
        check: Default::default(),
        site: WorkerSite {
            library: None,
            file: root.join(format!("{job}.worker.ts")),
            line: 1,
            queue_name: Some(queue.queue_name.clone()),
            queue_name_import: None,
            broadcast: false,
            worker_factory: None,
            broadcast_options_parameter: None,
            subjects: Vec::new(),
            subject_imports: Vec::new(),
            subjects_unreadable: false,
            jobs: vec![job.to_string()],
            job_imports: Vec::new(),
            dynamic_dispatch: false,
            processor_specifier: None,
            processor_file: None,
            sweep_calls: vec![sweep],
            wildcard: false,
            local_processor: false,
            dispatch_read: false,
            dispatch_uncertain: false,
            class_worker: false,
        },
        queue: Some(queue.clone()),
        alternative_targets: Default::default(),
        reachable_files: HashSet::new(),
    }
}

fn worker(root: &Path, queue: &QueueKey, job: &str, configured: bool) -> InternalWorker {
    worker_with_sweep(
        root,
        queue,
        job,
        SweepCall {
            case: job.to_string(),
            line: 1,
            module: "shared/maintenance.ts".to_string(),
            export: "sweep".to_string(),
            identity: "file:/shared/maintenance.ts".to_string(),
            configured,
            matches_configured_name: configured,
            origin_unresolved: false,
            unresolved_exports: Vec::new(),
        },
    )
}

#[test]
fn one_configured_sweep_anchors_resolved_module_outside_ordering_lanes() {
    let root = Path::new("/repo");
    let queue = QueueKey {
        queue_file: root.join("queue.ts"),
        queue_name: "maintenance".to_string(),
    };
    let daily = producer(root, "daily", "cleanup", 1);
    let family = producer(root, "family", "retention", 1);
    let key = |job: &str| JobKey {
        queue_file: queue.queue_file.clone(),
        queue_name: queue.queue_name.clone(),
        job: job.to_string(),
    };
    let producers = HashMap::from([(key("daily"), vec![&daily]), (key("family"), vec![&family])]);
    let workers = vec![
        worker(root, &queue, "anchor", true),
        worker(root, &queue, "daily", false),
        worker(root, &queue, "family", false),
    ];

    let (report, diagnostics) = findings(root, &producers, &workers, &EmptyTestScope);

    assert_eq!(report.len(), 1);
    assert!(report[0].message.contains("shared/maintenance.ts#sweep"));
    assert!(diagnostics.is_empty());
}

#[test]
fn unresolved_origin_emits_abstention_only_for_configured_matches() {
    let root = Path::new("/repo");
    let queue = QueueKey {
        queue_file: root.join("queue.ts"),
        queue_name: "maintenance".to_string(),
    };
    let daily = producer(root, "daily", "cleanup", 1);
    let family = producer(root, "family", "retention", 1);
    let key = |job: &str| JobKey {
        queue_file: queue.queue_file.clone(),
        queue_name: queue.queue_name.clone(),
        job: job.to_string(),
    };
    let producers = HashMap::from([(key("daily"), vec![&daily]), (key("family"), vec![&family])]);
    let workers = vec![
        worker_with_sweep(
            root,
            &queue,
            "daily",
            SweepCall {
                case: "daily".to_string(),
                line: 4,
                module: "shared/index.ts".to_string(),
                export: "sweep".to_string(),
                identity: "unresolved-origin:shared/index.ts:sweep".to_string(),
                configured: true,
                matches_configured_name: true,
                origin_unresolved: true,
                unresolved_exports: vec!["sweep".to_string()],
            },
        ),
        worker_with_sweep(
            root,
            &queue,
            "family",
            SweepCall {
                case: "family".to_string(),
                line: 8,
                module: "shared/alias.ts".to_string(),
                export: "tidy".to_string(),
                identity: "unresolved-origin:shared/alias.ts:tidy".to_string(),
                configured: false,
                matches_configured_name: false,
                origin_unresolved: true,
                unresolved_exports: vec!["sweep".to_string(), "tidy".to_string()],
            },
        ),
        worker_with_sweep(
            root,
            &queue,
            "other",
            SweepCall {
                case: "other".to_string(),
                line: 12,
                module: "shared/helper.ts".to_string(),
                export: "log".to_string(),
                identity: "unresolved-origin:shared/helper.ts:log".to_string(),
                configured: false,
                matches_configured_name: false,
                origin_unresolved: true,
                unresolved_exports: vec!["log".to_string(), "missing".to_string()],
            },
        ),
        worker(root, &queue, "anchor", true),
    ];

    let (report, diagnostics) = findings(root, &producers, &workers, &EmptyTestScope);

    assert!(report.is_empty());
    assert_eq!(diagnostics.len(), 2);
    assert!(diagnostics
        .iter()
        .all(|diag| diag.kind == DiagnosticKind::PolicyAbstention));
    assert!(diagnostics[0].message.contains("shared/index.ts#sweep"));
    assert!(diagnostics[1].message.contains("shared/alias.ts#tidy"));
}
