//! Applies the `projects.<name>.queues` file scope to a queue report.
//!
//! The globs narrow where findings are reported and which files an edge joins.
//! They do not narrow what is known: a producer and a worker still match when
//! one of them lies outside the globs, so narrowing never adds a finding.

use crate::graph_model::{CheckFinding, InternalProducer, InternalWorker};
use crate::source::relative_string;
use crate::types::{Diagnostic, QueueProducer, QueueWorker};
use crate::{QueueSide, TestScopeMatcher};
use std::path::Path;

/// Language frontends use line 0 on sites and have already applied their own globs.
const LANGUAGE_LINE: usize = 0;

pub(crate) fn file_in_scope(
    root: &Path,
    path: &Path,
    side: QueueSide,
    scope: &dyn TestScopeMatcher,
) -> bool {
    scope.in_queue_scope(side, &relative_string(root, path))
}

/// Whether a policy with its own `queues` key judges `path`. An empty list names
/// no files, so it leaves such a policy as it is without globs.
pub(crate) fn policy_in_scope(
    root: &Path,
    path: &Path,
    side: QueueSide,
    scope: &dyn TestScopeMatcher,
) -> bool {
    scope.queue_side_off(side) || file_in_scope(root, path, side, scope)
}

pub(crate) fn producer_in_scope(
    root: &Path,
    producer: &InternalProducer,
    scope: &dyn TestScopeMatcher,
) -> bool {
    producer.site.line == LANGUAGE_LINE
        || file_in_scope(root, &producer.site.file, QueueSide::Enqueues, scope)
}

pub(crate) fn policy_producer_in_scope(
    root: &Path,
    producer: &InternalProducer,
    scope: &dyn TestScopeMatcher,
) -> bool {
    scope.queue_side_off(QueueSide::Enqueues) || producer_in_scope(root, producer, scope)
}

pub(crate) fn worker_in_scope(
    root: &Path,
    worker: &InternalWorker,
    scope: &dyn TestScopeMatcher,
) -> bool {
    worker.site.line == LANGUAGE_LINE
        || file_in_scope(root, &worker.site.file, QueueSide::Workers, scope)
}

/// The producers in scope, as the report lists them.
pub(crate) fn public_producers(
    root: &Path,
    producers: &[InternalProducer],
    scope: &dyn TestScopeMatcher,
) -> Vec<QueueProducer> {
    producers
        .iter()
        .filter(|producer| producer_in_scope(root, producer, scope))
        .map(|producer| producer.public(root))
        .collect()
}

/// The workers in scope, as the report lists them.
pub(crate) fn public_workers(
    root: &Path,
    workers: &[InternalWorker],
    scope: &dyn TestScopeMatcher,
) -> Vec<QueueWorker> {
    workers
        .iter()
        .filter(|worker| worker_in_scope(root, worker, scope))
        .map(|worker| worker.public(root))
        .collect()
}

/// With the worker side off, no TypeScript producer is called unmatched.
pub(crate) fn judges_unmatched_producer(
    root: &Path,
    producer: &InternalProducer,
    scope: &dyn TestScopeMatcher,
) -> bool {
    producer.site.line == LANGUAGE_LINE
        || (!scope.queue_side_off(QueueSide::Workers) && producer_in_scope(root, producer, scope))
}

/// With the producer side off, no TypeScript worker is called unmatched, nor "not judged".
pub(crate) fn judges_unmatched_worker(
    root: &Path,
    worker: &InternalWorker,
    scope: &dyn TestScopeMatcher,
) -> bool {
    worker.site.line == LANGUAGE_LINE
        || (!scope.queue_side_off(QueueSide::Enqueues) && worker_in_scope(root, worker, scope))
}

type MatchedJob<'a> = (Vec<&'a InternalProducer>, Vec<&'a InternalWorker>);

/// The producers and workers of one job that may be joined by edges, or `None`
/// when either end lies outside the configured files.
pub(crate) fn matched_job<'a>(
    root: &Path,
    producers: &[&'a InternalProducer],
    workers: &[&'a InternalWorker],
    wildcard_in_scope: bool,
    scope: &dyn TestScopeMatcher,
) -> Option<MatchedJob<'a>> {
    let producers: Vec<_> = producers
        .iter()
        .copied()
        .filter(|producer| producer_in_scope(root, producer, scope))
        .collect();
    let workers: Vec<_> = workers
        .iter()
        .copied()
        .filter(|worker| worker_in_scope(root, worker, scope))
        .collect();
    (!producers.is_empty() && (!workers.is_empty() || wildcard_in_scope))
        .then_some((producers, workers))
}

/// Keep the findings reported at a file in scope of the side each kind follows.
///
/// `queue-cycle` is scoped where the cycle is built. `enqueue-and-wait` follows
/// `waitScopes`, and `empty-glob` is reported at a configuration file.
pub(crate) fn retain_findings(findings: &mut Vec<CheckFinding>, scope: &dyn TestScopeMatcher) {
    findings.retain(|finding| {
        let (side, needs) = match finding.kind.as_str() {
            "unmatched-producer" => (QueueSide::Enqueues, Some(QueueSide::Workers)),
            "invalid-job-id"
            | "debounce-ttl"
            | "scheduler-template-option"
            | "missing-job-option"
            | "unbounded-job-retention"
            | "mixed-priority"
            | "job-state-as-record"
            | "single-flight-ordering" => (QueueSide::Enqueues, None),
            // `self-dedup-enqueue` judges the worker whose processor enqueues.
            "self-dedup-enqueue" | "shared-queue-rate-limit" | "worker-rate-limit-per-process" => {
                (QueueSide::Workers, None)
            }
            // Both unmatched-worker kinds already passed judges_unmatched_worker
            // on the site. Their reported line can be a Kafka subscription line.
            _ => return true,
        };
        finding.line == LANGUAGE_LINE
            || (finding.is_standalone_policy() && scope.queue_side_off(side))
            || (scope.in_queue_scope(side, &finding.file)
                && !needs.is_some_and(|other| scope.queue_side_off(other)))
    });
}

pub(crate) fn retain_diagnostics(
    diagnostics: &mut Vec<Diagnostic>,
    side: QueueSide,
    scope: &dyn TestScopeMatcher,
) {
    diagnostics.retain(|diagnostic| {
        (diagnostic.is_standalone_policy() && scope.queue_side_off(side))
            || scope.in_queue_scope(side, &diagnostic.file)
    });
}

#[cfg(test)]
#[path = "file_scope_tests.rs"]
mod tests;
