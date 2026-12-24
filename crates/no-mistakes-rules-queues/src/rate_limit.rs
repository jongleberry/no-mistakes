use crate::cycles::self_dedup_findings;
use crate::extract::FileFacts;
use crate::extract_model::RateLimitSiteKind;
use crate::graph_model::{CheckFinding, InternalProducer, InternalWorker};
use crate::source::relative_string;
use crate::types::{Diagnostic, DiagnosticKind, QueueKey, Severity};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

#[path = "rate_limit_resolve.rs"]
mod resolve_exports;

pub(crate) use resolve_exports::resolve;

pub(super) fn findings(
    root: &Path,
    producers: &[InternalProducer],
    workers: &[InternalWorker],
    facts: &HashMap<PathBuf, FileFacts>,
    test_scope: &dyn crate::TestScopeMatcher,
) -> (Vec<CheckFinding>, Vec<Diagnostic>) {
    let (mut checks, mut diagnostics) = self_dedup_findings(root, producers, workers, test_scope);
    crate::file_scope::retain_diagnostics(&mut diagnostics, crate::QueueSide::Enqueues, test_scope);
    let (rate_checks, mut rate_diagnostics) =
        shared_rate_limits(root, producers, workers, facts, test_scope);
    checks.extend(rate_checks);
    let (worker_checks, worker_diagnostics) =
        crate::worker_rate_limit::findings(root, workers, facts, test_scope);
    checks.extend(worker_checks);
    rate_diagnostics.extend(worker_diagnostics);
    crate::file_scope::retain_diagnostics(
        &mut rate_diagnostics,
        crate::QueueSide::Workers,
        test_scope,
    );
    diagnostics.extend(rate_diagnostics);
    (checks, diagnostics)
}

fn shared_rate_limits(
    root: &Path,
    producers: &[InternalProducer],
    workers: &[InternalWorker],
    facts: &HashMap<PathBuf, FileFacts>,
    test_scope: &dyn crate::TestScopeMatcher,
) -> (Vec<CheckFinding>, Vec<Diagnostic>) {
    let mut checks = Vec::new();
    let mut diagnostics = Vec::new();
    for (path, file) in facts {
        if test_scope.is_match(root, path) {
            continue;
        }
        let file_workers: Vec<_> = workers
            .iter()
            .filter(|worker| worker.site.file == *path)
            .collect();
        for site in &file.rate_limits {
            let worker = file_workers[site.worker_index];
            judge(
                (root, path, site.line, test_scope),
                &site.kind,
                worker,
                producers,
                &mut checks,
                &mut diagnostics,
            );
        }
    }
    (checks, diagnostics)
}

fn judge(
    (root, path, line, test_scope): (&Path, &Path, usize, &dyn crate::TestScopeMatcher),
    kind: &RateLimitSiteKind,
    worker: &InternalWorker,
    producers: &[InternalProducer],
    checks: &mut Vec<CheckFinding>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if *kind != RateLimitSiteKind::Confirmed {
        if let Some(queue) = &worker.queue {
            if matches!(
                job_names(root, queue, producers, test_scope),
                JobNames::Known(names) if names.len() <= 1
            ) {
                return;
            }
        }
        diagnostics.push(Diagnostic {
            kind: DiagnosticKind::CheckAbstention,
            severity: Severity::Warning,
            file: relative_string(root, path),
            line,
            message: "the thrown RateLimitError could not be traced to a queue package, so this shared-queue rate limit was not judged".to_string(),
        });
        return;
    }
    let Some(queue) = &worker.queue else {
        diagnostics.push(abstain(
            root,
            path,
            line,
            "the worker queue did not resolve, so this rate limit was not judged",
        ));
        return;
    };
    let queue_name = &queue.queue_name;
    match job_names(root, queue, producers, test_scope) {
        JobNames::Unknown => {
            let message = format!(
                "the set of job names on `{queue_name}` is unknown, so this rate limit was not judged"
            );
            diagnostics.push(abstain(root, path, line, &message));
        }
        JobNames::Known(names) if names.len() > 1 => {
            let jobs = names.into_iter().collect::<Vec<_>>().join(", ");
            checks.push(CheckFinding {
                kind: "shared-queue-rate-limit".to_string(),
                file: relative_string(root, path),
                line,
                queue_file: Some(relative_string(root, &queue.queue_file)),
                queue_name: Some(queue_name.clone()),
                job: None,
                message: format!(
                    "`{queue_name}` carries more than one job ({jobs}), so this rate limit stalls every job on that queue. Move that job kind to its own queue, or use per-group rate limits."
                ),
                severity: None,
            });
        }
        JobNames::Known(_) => {}
    }
}

enum JobNames {
    Unknown,
    Known(BTreeSet<String>),
}

fn job_names(
    root: &Path,
    queue: &QueueKey,
    producers: &[InternalProducer],
    test_scope: &dyn crate::TestScopeMatcher,
) -> JobNames {
    let mut names = BTreeSet::new();
    let mut unknown = false;
    for producer in producers {
        if test_scope.is_match(root, &producer.site.file) || producer.queue.as_ref() != Some(queue)
        {
            continue;
        }
        match &producer.site.job {
            Some(job) => {
                names.insert(job.clone());
            }
            None => unknown = true,
        }
    }
    if unknown {
        JobNames::Unknown
    } else {
        JobNames::Known(names)
    }
}

fn abstain(root: &Path, path: &Path, line: usize, message: &str) -> Diagnostic {
    Diagnostic {
        kind: DiagnosticKind::AnalysisNote,
        severity: Severity::Warning,
        file: relative_string(root, path),
        line,
        message: message.to_string(),
    }
}
