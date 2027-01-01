//! The notes of a queue report about what it could not read or judge.
use crate::extract::FileFacts;
use crate::extract_debounce::DEBOUNCE_TTL_ABSTENTION;
use crate::graph_model::{dedup_sorted, InternalProducer, InternalWorker};
use crate::source::relative_string;
use crate::types::{Diagnostic, DiagnosticKind, Severity};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub fn diagnostics<S: crate::TestScopeMatcher>(
    root: &Path,
    facts: &HashMap<PathBuf, FileFacts>,
    producers: &[InternalProducer],
    workers: &[InternalWorker],
    test_scope: &S,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let broadcast_queues: HashSet<_> = producers
        .iter()
        .filter(|producer| producer.site.broadcast_publish)
        .filter_map(|producer| producer.queue.clone())
        .collect();
    for (path, facts) in facts {
        if crate::file_scope::file_in_scope(root, path, crate::QueueSide::Workers, test_scope) {
            out.extend(
                facts
                    .unresolved_processor_paths
                    .iter()
                    .filter(|path| !facts.forwarding.workers.contains_key(&path.worker_line))
                    .map(|processor| Diagnostic {
                        kind: DiagnosticKind::ProcessorWarning,
                        severity: Severity::Warning,
                        file: relative_string(root, path),
                        line: processor.argument_line,
                        message: "cannot determine queue processor path".into(),
                    }),
            );
        }
        let side = crate::QueueSide::Enqueues;
        let enqueue_side = crate::file_scope::file_in_scope(root, path, side, test_scope);
        if crate::file_scope::policy_in_scope(root, path, side, test_scope)
            && !test_scope.is_match(root, path)
        {
            out.extend(
                facts
                    .policy_notes
                    .iter()
                    .copied()
                    .chain(
                        facts
                            .debounce_ttl_abstentions
                            .iter()
                            .filter(|_| enqueue_side)
                            .map(|&line| {
                                (line, DEBOUNCE_TTL_ABSTENTION, DiagnosticKind::AnalysisNote)
                            }),
                    )
                    .map(|(line, message, kind)| Diagnostic {
                        kind,
                        severity: Severity::Warning,
                        file: relative_string(root, path),
                        line,
                        message: message.to_string(),
                    }),
            );
        }
        for (line, message) in facts.diagnostics.iter().filter(|_| enqueue_side) {
            out.push(Diagnostic {
                kind: DiagnosticKind::AnalysisNote,
                severity: Severity::Warning,
                file: relative_string(root, path),
                line: *line,
                message: message.clone(),
            });
        }
    }
    out.extend(
        producers
            .iter()
            .filter(|p| crate::file_scope::producer_in_scope(root, p, test_scope))
            .filter(|p| crate::factory_coverage::visible_producer(facts, p))
            .filter_map(|p| unresolved_producer(root, p)),
    );
    for worker in workers
        .iter()
        .filter(|w| crate::file_scope::worker_in_scope(root, w, test_scope))
    {
        let mut warn = |kind, message: &str| {
            out.push(Diagnostic {
                kind,
                severity: Severity::Warning,
                file: relative_string(root, &worker.site.file),
                line: worker.site.line,
                message: message.to_string(),
            });
        };
        let uncertain_subscription = (worker.site.broadcast && worker.site.subjects_unreadable)
            || (worker.site.broadcast_uncertain
                && worker
                    .queue
                    .as_ref()
                    .is_some_and(|queue| broadcast_queues.contains(queue)));
        if crate::factory_coverage::visible_worker(facts, worker)
            && (worker.queue.is_none() || uncertain_subscription)
        {
            warn(
                crate::broadcast::diagnostic_kind(uncertain_subscription),
                "dynamic or unresolved queue worker",
            );
        }
        if let Some(message) = processor_warning(worker, facts) {
            warn(DiagnosticKind::ProcessorWarning, message);
        }
    }
    dedup_sorted(out)
}

fn unresolved_producer(root: &Path, producer: &InternalProducer) -> Option<Diagnostic> {
    (producer.queue.is_none() || producer.site.job.is_none()).then(|| Diagnostic {
        kind: crate::broadcast::diagnostic_kind(producer.site.broadcast_publish),
        severity: Severity::Warning,
        file: relative_string(root, &producer.site.file),
        line: producer.site.line,
        message: "dynamic or unresolved queue producer".to_string(),
    })
}

fn processor_warning(
    worker: &InternalWorker,
    facts: &HashMap<PathBuf, FileFacts>,
) -> Option<&'static str> {
    let Some(module) = worker.site.processor_specifier.as_ref() else {
        return (worker.site.local_processor
            && (!worker.site.dispatch_read || worker.site.dispatch_uncertain))
            .then_some("cannot determine job dispatch in queue worker processor");
    };
    let Some(file) = &worker.site.processor_file else {
        return Some("cannot resolve queue worker processor");
    };
    if worker.site.dispatch_read {
        return worker
            .site
            .dispatch_uncertain
            .then_some("cannot determine job dispatch in queue worker processor");
    }
    let processor = &facts[file];
    (module.uncertain_dispatch(processor)
        || (worker.site.jobs.is_empty() && !worker.site.accepts_all_jobs(processor)))
    .then_some("cannot determine job dispatch in queue worker processor")
}

/// Wildcard abstentions only. Named filters are judged per job by UnreadableWorkers.
/// Keep excluded workers private by locating their abstentions at the producer.
pub(crate) fn abstentions(
    root: &Path,
    facts: &HashMap<PathBuf, FileFacts>,
    workers: &[InternalWorker],
    scope: &dyn crate::TestScopeMatcher,
    queues: &HashMap<crate::types::QueueKey, Vec<&InternalProducer>>,
) -> Vec<Diagnostic> {
    let mut notes = Vec::new();
    let mut warn = |path: &Path, line| {
        notes.push(Diagnostic {
            kind: DiagnosticKind::CheckAbstention,
            severity: Severity::Warning,
            file: relative_string(root, path),
            line,
            message: "unmatched-producer was not judged because queue worker dispatch is uncertain"
                .into(),
        });
    };
    let mut excluded = std::collections::HashSet::new();
    for worker in workers {
        let Some(queue) = worker.queue.as_ref() else {
            continue;
        };
        if !worker.site.wildcard || queues.get(queue).is_none_or(Vec::is_empty) {
            continue;
        }
        let unresolved = facts.get(&worker.site.file).is_some_and(|file| {
            file.unresolved_processor_paths
                .iter()
                .any(|path| path.worker_line == worker.site.line)
        });
        let included = crate::file_scope::worker_in_scope(root, worker, scope)
            && !scope.is_match(root, &worker.site.file);
        let unknown_filter = !included && crate::broadcast::unreadable_subscription(&worker.site);
        if !unknown_filter && !unresolved && processor_warning(worker, facts).is_none() {
            continue;
        }
        if included {
            warn(&worker.site.file, worker.site.line);
        } else if excluded.insert(queue) {
            for producer in &queues[queue] {
                warn(&producer.site.file, producer.site.line);
            }
        }
    }
    notes
}
