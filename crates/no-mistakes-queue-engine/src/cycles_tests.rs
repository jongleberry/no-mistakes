use super::queue_cycles;
use crate::boundary::EmptyTestScope;
use crate::extract::{ProducerSite, WorkerSite};
use crate::extract_model::{EnqueuePriority, ProducerBinding};
use crate::graph_model::{InternalProducer, InternalWorker};
use crate::types::QueueKey;
use std::path::PathBuf;

fn site(worker_index: Option<usize>) -> ProducerSite {
    ProducerSite {
        file: PathBuf::from("/repo/workers/side.ts"),
        line: 4,
        binding: ProducerBinding::Named("leaf".to_string()),
        job: Some("ping".to_string()),
        job_import: None,
        raw_job: None,
        worker_index,
        ordering_key: None,
        possible: false,
        job_possible: false,
        scheduler_start: None,
        dedup_case: None,
        self_dedup: false,
        glide_only: false,
        broadcast_publish: false,
        priority: EnqueuePriority::Unprioritized,
    }
}

#[test]
fn cycle_edges_skip_a_missing_worker_and_an_unresolved_worker_queue() {
    let root = PathBuf::from("/repo");
    let file = PathBuf::from("/repo/workers/side.ts");
    let queues = root.join("queues.ts");
    let target = Some(QueueKey {
        queue_file: queues,
        queue_name: "leaf".to_string(),
    });
    let producers = vec![
        InternalProducer {
            site: site(Some(3)),
            queue: target.clone(),
            library: None,
        },
        InternalProducer {
            site: site(Some(0)),
            queue: target,
            library: None,
        },
    ];
    let workers = vec![InternalWorker {
        check: Default::default(),
        site: WorkerSite {
            library: None,
            file,
            line: 2,
            queue_name: None,
            queue_name_import: None,
            broadcast: false,
            broadcast_uncertain: false,
            worker_factory: None,
            broadcast_options_parameter: None,
            subjects: Vec::new(),
            subject_imports: Vec::new(),
            subjects_unreadable: false,
            jobs: vec!["ping".to_string()],
            job_imports: Vec::new(),
            dynamic_dispatch: false,
            processor_specifier: None,
            processor_file: None,
            sweep_calls: Vec::new(),
            wildcard: false,
            local_processor: false,
            dispatch_read: false,
            dispatch_uncertain: false,
            class_worker: false,
        },
        queue: None,
        alternative_targets: Default::default(),
        reachable_files: Default::default(),
    }];
    let findings = queue_cycles(&root, &producers, &workers, &EmptyTestScope);
    assert!(
        findings.is_empty(),
        "an enqueue is not a cycle edge without its worker queue: {findings:?}"
    );
}

#[test]
fn cycle_walk_visits_a_queue_that_does_not_enqueue() {
    let root = PathBuf::from("/repo");
    let file = root.join("workers/side.ts");
    let queues = root.join("queues.ts");
    let producers = vec![InternalProducer {
        site: ProducerSite {
            file: file.clone(),
            line: 4,
            binding: ProducerBinding::Named("leaf".to_string()),
            job: Some("ping".to_string()),
            job_import: None,
            raw_job: None,
            worker_index: Some(0),
            ordering_key: None,
            possible: false,
            job_possible: false,
            scheduler_start: None,
            dedup_case: None,
            self_dedup: false,
            glide_only: false,
            broadcast_publish: false,
            priority: EnqueuePriority::Unprioritized,
        },
        queue: Some(QueueKey {
            queue_file: queues.clone(),
            queue_name: "leaf".to_string(),
        }),
        library: None,
    }];
    let workers = vec![InternalWorker {
        check: Default::default(),
        site: WorkerSite {
            library: None,
            file,
            line: 2,
            queue_name: Some("side".to_string()),
            queue_name_import: None,
            broadcast: false,
            broadcast_uncertain: false,
            worker_factory: None,
            broadcast_options_parameter: None,
            subjects: Vec::new(),
            subject_imports: Vec::new(),
            subjects_unreadable: false,
            jobs: vec!["ping".to_string()],
            job_imports: Vec::new(),
            dynamic_dispatch: false,
            processor_specifier: None,
            processor_file: None,
            sweep_calls: Vec::new(),
            wildcard: false,
            local_processor: false,
            dispatch_read: false,
            dispatch_uncertain: false,
            class_worker: false,
        },
        queue: Some(QueueKey {
            queue_file: queues,
            queue_name: "side".to_string(),
        }),
        alternative_targets: Default::default(),
        reachable_files: Default::default(),
    }];
    let findings = queue_cycles(&root, &producers, &workers, &EmptyTestScope);
    assert!(
        findings.is_empty(),
        "a one-way enqueue is not a cycle: {findings:?}"
    );
}
