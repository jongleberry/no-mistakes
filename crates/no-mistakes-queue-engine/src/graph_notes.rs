//! The notes of a queue report about what it could not read or judge.
use crate::extract::FileFacts;
use crate::extract_debounce::DEBOUNCE_TTL_ABSTENTION;
use crate::graph_model::{dedup_sorted, InternalProducer, InternalWorker};
use crate::source::relative_string;
use crate::types::{Diagnostic, DiagnosticKind, Severity};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub fn diagnostics<S: crate::TestScopeMatcher>(
    root: &Path,
    facts: &HashMap<PathBuf, FileFacts>,
    producers: &[InternalProducer],
    workers: &[InternalWorker],
    test_scope: &S,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (path, facts) in facts {
        if crate::file_scope::file_in_scope(root, path, crate::QueueSide::Workers, test_scope) {
            out.extend(
                facts
                    .unresolved_processor_paths
                    .iter()
                    .map(|line| Diagnostic {
                        kind: DiagnosticKind::ProcessorWarning,
                        severity: Severity::Warning,
                        file: relative_string(root, path),
                        line: *line,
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
        if worker.queue.is_none() {
            warn(
                DiagnosticKind::AnalysisNote,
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
        kind: DiagnosticKind::AnalysisNote,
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
    let module = worker.site.processor_specifier.as_ref()?;
    let Some(file) = &worker.site.processor_file else {
        return Some("cannot resolve queue worker processor");
    };
    let processor = &facts[file];
    // Forwarding the job can hide a second dispatcher even after a literal match.
    let untracked_default =
        module.default_export && processor.has_default_function && !processor.tracked_default_job;
    (processor.referenced_jobs_dynamic
        || untracked_default
        || (worker.site.jobs.is_empty() && !worker.site.accepts_all_jobs(processor)))
    .then_some("cannot determine job dispatch in queue worker processor")
}
