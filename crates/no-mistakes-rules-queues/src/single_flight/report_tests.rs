use super::{findings, producer_supports_ordering};
use crate::boundary::EmptyTestScope;
use crate::extract_model::{
    EnqueuePriority, OrderingKey, ProducerBinding, ProducerSite, QueueLibrary, SweepCall,
    WorkerSite,
};
use crate::graph_model::{InternalProducer, InternalWorker};
use crate::types::{JobKey, QueueKey};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

fn provenance(library: Option<QueueLibrary>) -> InternalProducer {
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
            self_dedup: false,
            priority: EnqueuePriority::Unprioritized,
        },
        queue: None,
        library,
    }
}

#[test]
fn only_proven_bullmq_producers_skip_ordering_lanes() {
    assert!(!producer_supports_ordering(&provenance(Some(
        QueueLibrary::BullMq
    ))));
    assert!(producer_supports_ordering(&provenance(Some(
        QueueLibrary::GlideMq
    ))));
    assert!(producer_supports_ordering(&provenance(None)));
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
        library: None,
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

    let report = findings(root, &producers, &workers, &EmptyTestScope);

    assert_eq!(report.len(), 1);
    assert!(report[0].message.contains("shared/maintenance.ts#sweep"));
}
