use crate::class_fields::FIELD_ID;
use crate::extract_model::ProducerBinding;
use crate::graph_model::{CheckFinding, InternalProducer, InternalWorker};
use crate::source::relative_string;
use crate::types::{Diagnostic, DiagnosticKind, JobKey, QueueKey, Severity};
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[path = "graph_checks_workers.rs"]
mod workers;
pub(super) use workers::unmatched_workers;

pub(super) fn index_producers(
    producers: &[InternalProducer],
) -> HashMap<JobKey, Vec<&InternalProducer>> {
    producers
        .iter()
        .filter_map(|p| p.job_key())
        .fold(HashMap::new(), |mut map, producer| {
            map.entry(producer.0).or_default().push(producer.1);
            map
        })
}

pub(super) fn index_workers<'a, 'b>(
    workers: &'a [InternalWorker],
    jobs: impl Iterator<Item = &'b JobKey>,
    facts: &HashMap<std::path::PathBuf, crate::extract::FileFacts>,
) -> HashMap<JobKey, Vec<&'a InternalWorker>> {
    let mut index = HashMap::<_, Vec<_>>::new();
    for (job, worker) in workers.iter().flat_map(InternalWorker::job_keys) {
        index.entry(job).or_default().push(worker);
    }
    // A resolved processor with no dispatch accepts the queue's jobs. A
    // wildcard alone can also mean unreadable dispatch, so it is insufficient.
    let mut by_queue = HashMap::<_, Vec<_>>::new();
    for worker in workers {
        let Some(queue) = &worker.queue else {
            continue;
        };
        if !worker.alternative_targets.all.is_empty() || accepts_every_job(worker, facts) {
            by_queue.entry(queue).or_default().push(worker);
        }
    }
    for job in jobs {
        if let Some(processors) = by_queue.get(&queue_key(job)) {
            index.entry(job.clone()).or_default().extend(
                processors
                    .iter()
                    .copied()
                    .filter(|worker| !worker.site.jobs.contains(&job.job))
                    .filter(|worker| crate::broadcast::accepts_subject(&worker.site, &job.job)),
            );
        }
    }
    index
}

fn accepts_every_job(
    worker: &InternalWorker,
    facts: &HashMap<std::path::PathBuf, crate::extract::FileFacts>,
) -> bool {
    if worker.site.dispatch_uncertain {
        return false;
    }
    if worker.site.processor_specifier.is_some() {
        let Some(file) = &worker.site.processor_file else {
            return false;
        };
        return worker.site.accepts_all_jobs(&facts[file]);
    }
    worker.site.dispatch_read && worker.site.jobs.is_empty()
}

pub(super) fn queue_key(job: &JobKey) -> QueueKey {
    QueueKey {
        queue_file: job.queue_file.clone(),
        queue_name: job.queue_name.clone(),
    }
}

pub(super) fn wildcard_workers<'a>(
    workers: impl IntoIterator<Item = &'a InternalWorker>,
) -> HashMap<QueueKey, Vec<&'a InternalWorker>> {
    workers
        .into_iter()
        .filter(|worker| worker.site.wildcard)
        .filter_map(|worker| worker.queue.clone().map(|queue| (queue, worker)))
        .fold(HashMap::new(), |mut map, (queue, worker)| {
            map.entry(queue).or_default().push(worker);
            map
        })
}

pub(super) fn wildcard_covers_job(
    workers: &HashMap<QueueKey, Vec<&InternalWorker>>,
    queue: &QueueKey,
    job: &str,
) -> bool {
    workers.get(queue).is_some_and(|workers| {
        workers
            .iter()
            .any(|worker| crate::broadcast::possibly_accepts_subject(&worker.site, job))
    })
}

pub(super) fn record_unmatched_producers(
    root: &Path,
    producers_for_job: &[&InternalProducer],
    unreadable: &UnreadableWorkers,
    test_scope: &dyn crate::TestScopeMatcher,
    check: &mut Vec<CheckFinding>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for producer in producers_for_job {
        if test_scope.is_match(root, &producer.site.file)
            || !crate::file_scope::judges_unmatched_producer(root, producer, test_scope)
        {
            continue;
        }
        let blocking_workers = unreadable.that_may_handle(producer);
        if blocking_workers.is_empty() {
            check.push(producer.unmatched(root));
        } else {
            diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                file: relative_string(root, &producer.site.file),
                line: producer.site.line,
                message: format!(
                    "unmatched-producer was not judged because unresolved workers at {} could handle this queue",
                    blocking_workers.join(", ")
                ),
                kind: DiagnosticKind::AnalysisNote,
            });
        }
    }
}

/// Workers without a readable queue name that could handle one job.
pub(super) struct UnreadableWorkers {
    /// Reach the queue's file, or name the queue by an import.
    reaching: Vec<String>,
    /// Class workers. NestJS services and classes hold their queues in fields,
    /// so such a worker could handle the job of any field-held queue.
    classes: Vec<String>,
    held_in_fields: bool,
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
        Self {
            reaching: locations(&|worker| {
                worker.site.queue_name_import.is_some()
                    || worker.reachable_files.contains(&job.queue_file)
            }),
            classes: locations(&|worker| worker.site.class_worker),
            held_in_fields: field_only.contains(job.queue_name.as_str()),
        }
    }

    fn that_may_handle(&self, producer: &InternalProducer) -> Vec<&str> {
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
