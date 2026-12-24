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

pub(super) fn index_workers(workers: &[InternalWorker]) -> HashMap<JobKey, Vec<&InternalWorker>> {
    workers
        .iter()
        .flat_map(InternalWorker::job_keys)
        .fold(HashMap::new(), |mut map, worker| {
            map.entry(worker.0).or_default().push(worker.1);
            map
        })
}

pub(super) fn queue_key(job: &JobKey) -> QueueKey {
    QueueKey {
        queue_file: job.queue_file.clone(),
        queue_name: job.queue_name.clone(),
    }
}

pub(super) fn wildcard_queues(workers: &[InternalWorker]) -> HashSet<QueueKey> {
    workers
        .iter()
        .filter(|w| w.site.wildcard)
        .filter_map(|w| w.queue.clone())
        .collect()
}

pub(super) fn record_unmatched_producers(
    root: &Path,
    job: &JobKey,
    producers_for_job: &[&InternalProducer],
    workers: &[InternalWorker],
    field_only: &HashSet<&str>,
    test_scope: &dyn crate::TestScopeMatcher,
    check: &mut Vec<CheckFinding>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let blocking = unresolved_workers_for_job(root, workers, job);
    let class_workers = unnamed_class_workers(root, workers, job);
    let named_by_fields = field_only.contains(job.queue_name.as_str());
    for producer in producers_for_job {
        if test_scope.is_match(root, &producer.site.file) {
            continue;
        }
        let mut blocking_workers = blocking.clone();
        if named_by_fields || matches!(producer.site.binding, ProducerBinding::Local(FIELD_ID..)) {
            blocking_workers.extend(class_workers.iter().cloned());
            blocking_workers.sort();
            blocking_workers.dedup();
        }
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

/// Class workers whose queue name is not readable. NestJS services and classes
/// hold their queues in fields, so such a worker could handle any of those jobs.
fn unnamed_class_workers(root: &Path, workers: &[InternalWorker], job: &JobKey) -> Vec<String> {
    workers
        .iter()
        .filter(|worker| worker.site.class_worker && unnamed(worker) && handles(worker, job))
        .map(|worker| location(root, worker))
        .collect()
}

fn unresolved_workers_for_job(
    root: &Path,
    workers: &[InternalWorker],
    job: &JobKey,
) -> Vec<String> {
    workers
        .iter()
        .filter(|worker| {
            unnamed(worker)
                && handles(worker, job)
                && (worker.site.queue_name_import.is_some()
                    || worker.reachable_files.contains(&job.queue_file))
        })
        .map(|worker| location(root, worker))
        .collect()
}

fn unnamed(worker: &InternalWorker) -> bool {
    worker.queue.is_none() && worker.site.queue_name.is_none()
}

fn handles(worker: &InternalWorker, job: &JobKey) -> bool {
    worker.site.wildcard || worker.site.jobs.iter().any(|handled| handled == &job.job)
}

fn location(root: &Path, worker: &InternalWorker) -> String {
    format!(
        "{}:{}",
        relative_string(root, &worker.site.file),
        worker.site.line
    )
}
