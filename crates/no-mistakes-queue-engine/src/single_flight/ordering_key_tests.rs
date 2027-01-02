use super::producer_supports_ordering;
use crate::extract_model::{EnqueuePriority, ProducerBinding, ProducerSite, QueueLibrary};
use crate::graph_model::InternalProducer;
use std::path::PathBuf;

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
            broadcast_publish: false,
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
