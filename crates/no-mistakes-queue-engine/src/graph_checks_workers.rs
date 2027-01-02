//! Workers whose jobs nothing enqueues.
use super::queue_key;
use crate::graph_model::{CheckFinding, InternalProducer, InternalWorker};
use crate::source::relative_string;
use crate::types::{Diagnostic, DiagnosticKind, JobKey, QueueKey, Severity};
use std::collections::{HashMap, HashSet};
use std::path::Path;

const FIELD_ONLY_MESSAGE: &str = "unmatched-worker was not judged because only a class field declares this queue, and calls through inherited fields, getters or other objects are not read";
const CLASS_WORKER_MESSAGE: &str = "unmatched-worker was not judged because this worker is a class, and queues injected into its producers are not read";

pub(in crate::graph_build) fn unmatched_workers(
    root: &Path,
    workers: &[InternalWorker],
    producers_for_job: &HashMap<JobKey, Vec<&InternalProducer>>,
    producers: &[InternalProducer],
    field_only: &HashSet<&str>,
    test_scope: &dyn crate::TestScopeMatcher,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<CheckFinding> {
    let unresolved = unresolved_locations(root, producers);
    let mut out = Vec::new();
    for worker in workers {
        if matches!(
            worker.check,
            crate::graph_model::WorkerCheck::BrokerProduced
        ) || test_scope.is_match(root, &worker.site.file)
            || !crate::file_scope::judges_unmatched_worker(root, worker, test_scope)
        {
            continue;
        }
        // The edge index omits rejected handlers even when their job is produced.
        if let Some(queue) = &worker.queue {
            for job in &worker.site.jobs {
                if !crate::broadcast::possibly_accepts_subject(&worker.site, job) {
                    out.push(worker.unmatched(
                        root,
                        &JobKey {
                            queue_file: queue.queue_file.clone(),
                            queue_name: queue.queue_name.clone(),
                            job: job.clone(),
                        },
                    ));
                }
            }
        }
        let mut not_judged = None;
        for (job, _) in worker.job_keys() {
            if producers_for_job.contains_key(&job) {
                continue;
            }
            if worker.site.class_worker {
                not_judged = Some(CLASS_WORKER_MESSAGE);
                continue;
            }
            if field_only.contains(job.queue_name.as_str()) {
                not_judged = Some(FIELD_ONLY_MESSAGE);
                continue;
            }
            let queue = queue_key(&job);
            let mut lines = unresolved.by_queue.get(&queue).cloned().unwrap_or_default();
            if let Some(job_lines) = unresolved.by_job.get(&job.job) {
                lines.extend(job_lines.iter().cloned());
            }
            lines.extend(unresolved.any_queue.iter().cloned());
            lines.sort();
            lines.dedup();
            if lines.is_empty() {
                out.push(worker.unmatched(root, &job));
            } else {
                out.push(unresolved_worker(root, worker, &job, &lines));
            }
        }
        if let Some(message) = not_judged {
            diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                file: relative_string(root, &worker.site.file),
                line: worker.site.line,
                message: message.to_string(),
                kind: DiagnosticKind::AnalysisNote,
            });
        }
    }
    out
}

struct UnresolvedLocations {
    by_queue: HashMap<QueueKey, Vec<String>>,
    by_job: HashMap<String, Vec<String>>,
    any_queue: Vec<String>,
}

fn unresolved_locations(root: &Path, producers: &[InternalProducer]) -> UnresolvedLocations {
    let mut out = UnresolvedLocations {
        by_queue: HashMap::new(),
        by_job: HashMap::new(),
        any_queue: Vec::new(),
    };
    for producer in producers {
        let line = format!(
            "{}:{}",
            relative_string(root, &producer.site.file),
            producer.site.line
        );
        match (&producer.queue, producer.site.job.as_deref()) {
            (Some(queue), None) => out.by_queue.entry(queue.clone()).or_default().push(line),
            // An unresolved queue may feed this job on any queue definition.
            (None, Some(job)) => out.by_job.entry(job.to_string()).or_default().push(line),
            (None, None) => out.any_queue.push(line),
            (Some(_), Some(_)) => {}
        }
    }
    for lines in out.by_queue.values_mut() {
        lines.sort();
        lines.dedup();
    }
    for lines in out.by_job.values_mut() {
        lines.sort();
        lines.dedup();
    }
    out.any_queue.sort();
    out.any_queue.dedup();
    out
}

fn unresolved_worker(
    root: &Path,
    worker: &InternalWorker,
    job: &JobKey,
    lines: &[String],
) -> CheckFinding {
    let mut finding = worker.unmatched(root, job);
    finding.kind = "unmatched-worker-unresolved-producers".to_string();
    finding.message = format!(
        "unresolved producers at {}; the handler is not known to be dead",
        lines.join(", ")
    );
    finding
}
