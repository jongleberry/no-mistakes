use super::{findings, supports_ordering};
use crate::boundary::EmptyTestScope;
use crate::extract_model::{
    EnqueuePriority, FileFacts, LocalQueue, OrderingKey, ProducerBinding, ProducerSite,
    QueueLibrary, SweepCall, WorkerSite,
};
use crate::graph_model::{InternalProducer, InternalWorker};
use crate::types::{JobKey, QueueKey};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

fn job(path: &str) -> JobKey {
    JobKey {
        queue_file: PathBuf::from(path),
        queue_name: "maintenance".to_string(),
        job: "daily".to_string(),
    }
}

fn facts(libraries: &[Option<QueueLibrary>]) -> HashMap<PathBuf, FileFacts> {
    let queue_file = PathBuf::from("queues.ts");
    let mut file = FileFacts::default();
    for (index, library) in libraries.iter().enumerate() {
        let declaration = index as u32;
        file.queue_declarations
            .insert(declaration, LocalQueue::Known("maintenance".to_string()));
        if let Some(library) = library {
            file.queue_declaration_libraries
                .insert(declaration, *library);
        }
    }
    HashMap::from([(queue_file, file)])
}

#[test]
fn proven_bullmq_only_queues_do_not_use_ordering_lanes() {
    assert!(!supports_ordering(
        &facts(&[Some(QueueLibrary::BullMq)]),
        &job("queues.ts"),
    ));
}

#[test]
fn glide_or_unknown_queue_construction_keeps_ordering_lanes() {
    assert!(supports_ordering(
        &facts(&[Some(QueueLibrary::GlideMq)]),
        &job("queues.ts"),
    ));
    assert!(supports_ordering(&facts(&[None]), &job("queues.ts")));
    assert!(supports_ordering(
        &facts(&[Some(QueueLibrary::BullMq), None]),
        &job("queues.ts"),
    ));
}

#[test]
fn missing_or_unmatched_queue_definitions_do_not_prove_bullmq() {
    assert!(supports_ordering(&HashMap::new(), &job("queues.ts")));
    let mut by_file = facts(&[Some(QueueLibrary::BullMq)]);
    let file = by_file.get_mut(&PathBuf::from("queues.ts")).unwrap();
    file.queue_declarations.remove(&0);
    file.queue_declaration_libraries.remove(&0);
    file.queue_declarations
        .insert(9, LocalQueue::Known("other".to_string()));
    file.queue_declaration_libraries
        .insert(9, QueueLibrary::BullMq);
    assert!(supports_ordering(&by_file, &job("queues.ts")));
}

fn producer(root: &Path, job: &str, key: &str, line: usize) -> InternalProducer {
    InternalProducer {
        site: ProducerSite {
            file: root.join(format!("{job}.producer.ts")),
            line,
            binding: ProducerBinding::Unknown,
            job: Some(job.to_string()),
            job_import: None,
            raw_job: None,
            worker_index: None,
            ordering_key: Some(OrderingKey::Static(key.to_string())),
            self_dedup: false,
            priority: EnqueuePriority::Unprioritized,
        },
        queue: None,
    }
}

fn worker(root: &Path, queue: &QueueKey, job: &str, configured: bool) -> InternalWorker {
    InternalWorker {
        site: WorkerSite {
            file: root.join(format!("{job}.worker.ts")),
            line: 1,
            queue_name: Some(queue.queue_name.clone()),
            queue_name_import: None,
            jobs: vec![job.to_string()],
            processor_specifier: None,
            processor_file: None,
            sweep_calls: vec![SweepCall {
                case: job.to_string(),
                module: "shared/maintenance.ts".to_string(),
                export: "sweep".to_string(),
                identity: "file:/shared/maintenance.ts".to_string(),
                configured,
            }],
            wildcard: false,
        },
        queue: Some(queue.clone()),
        reachable_files: HashSet::new(),
    }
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

    let report = findings(root, &producers, &workers, &HashMap::new(), &EmptyTestScope);

    assert_eq!(report.len(), 1);
    assert!(report[0].message.contains("shared/maintenance.ts#sweep"));
}
