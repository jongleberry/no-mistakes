use crate::class_fields::FIELD_ID;
use crate::extract_model::ProducerBinding;
use crate::graph_model::{InternalProducer, InternalWorker};
use crate::source::relative_string;
use crate::types::JobKey;
use std::collections::HashSet;
use std::path::Path;

/// Workers whose queue or subscription prevents a definite match.
pub(crate) struct UnreadableWorkers {
    /// Reach the queue's file, or name the queue by an import.
    reaching: Vec<String>,
    /// Class workers. NestJS services and classes hold their queues in fields,
    /// so such a worker could handle the job of any field-held queue.
    classes: Vec<String>,
    held_in_fields: bool,
    pub(super) uncertain_filter: bool,
}

impl UnreadableWorkers {
    pub fn new(
        root: &Path,
        job: &JobKey,
        workers: &[InternalWorker],
        field_only: &HashSet<&str>,
    ) -> Self {
        let locations = |wanted: &dyn Fn(&InternalWorker) -> bool| {
            workers
                .iter()
                .filter(|worker| unnamed(worker) && handles(worker, job) && wanted(worker))
                .map(|worker| location(root, worker))
                .collect()
        };
        let queue = super::queue_key(job);
        Self {
            // Named handlers with an unreadable filter are absent from the
            // certain edge index. Keep this evidence private even outside scope.
            uncertain_filter: workers.iter().any(|worker| {
                worker.site.broadcast
                    && worker.site.subjects_unreadable
                    && worker.queue.as_ref() == Some(&queue)
                    && handles(worker, job)
            }),
            reaching: locations(&|worker| {
                worker.site.queue_name_import.is_some()
                    || worker.reachable_files.contains(&job.queue_file)
            }),
            classes: locations(&|worker| worker.site.class_worker),
            held_in_fields: field_only.contains(job.queue_name.as_str()),
        }
    }

    pub(super) fn that_may_handle(&self, producer: &InternalProducer) -> Vec<&str> {
        let in_field = self.held_in_fields
            || matches!(producer.site.binding, ProducerBinding::Local(FIELD_ID..));
        let classes = self.classes.iter().filter(|_| in_field);
        let mut lines = self
            .reaching
            .iter()
            .chain(classes)
            .map(String::as_str)
            .collect::<Vec<_>>();
        lines.sort_unstable();
        lines.dedup();
        lines
    }
}

fn unnamed(worker: &InternalWorker) -> bool {
    worker.queue.is_none() && worker.site.queue_name.is_none()
}

fn handles(worker: &InternalWorker, job: &JobKey) -> bool {
    (worker.site.wildcard || worker.site.jobs.iter().any(|handled| handled == &job.job))
        && crate::broadcast::possibly_accepts_subject(&worker.site, &job.job)
}

fn location(root: &Path, worker: &InternalWorker) -> String {
    format!(
        "{}:{}",
        relative_string(root, &worker.site.file),
        worker.site.line
    )
}
