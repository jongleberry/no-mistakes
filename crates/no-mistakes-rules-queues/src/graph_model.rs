use crate::extract::FileFacts;
use crate::extract_debounce::DEBOUNCE_TTL_ABSTENTION;
use crate::source::relative_string;
use crate::types::{
    Diagnostic, DiagnosticKind, Edge, JobKey, QueueJobNode, QueueKey, QueueProducer, QueueWorker,
    Severity,
};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckSeverity {
    Error,
    Advisory,
}

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckFinding {
    pub kind: String,
    pub file: String,
    pub line: usize,
    pub queue_file: Option<String>,
    pub queue_name: Option<String>,
    pub job: Option<String>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub severity: Option<CheckSeverity>,
}

impl CheckFinding {
    pub fn is_advisory(&self) -> bool {
        self.severity == Some(CheckSeverity::Advisory)
    }

    /// Enabled by its own top-level `queues` key, so it needs no producer or
    /// worker globs.
    pub fn is_standalone_policy(&self) -> bool {
        STANDALONE_POLICIES.contains(&self.kind.as_str())
    }
}

const STANDALONE_POLICIES: [&str; 4] = [
    "job-state-as-record",
    "missing-job-option",
    "single-flight-ordering",
    "unbounded-job-retention",
];

impl Diagnostic {
    pub fn is_standalone_policy(&self) -> bool {
        self.kind == DiagnosticKind::PolicyAbstention
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckReport<'a> {
    pub findings: &'a [CheckFinding],
    pub diagnostics: &'a [Diagnostic],
}

pub fn format_diagnostic(diagnostic: &Diagnostic) -> String {
    format!(
        "{}: {}:{} {}",
        diagnostic.severity, diagnostic.file, diagnostic.line, diagnostic.message
    )
}

pub fn is_check_warning(diagnostic: &Diagnostic) -> bool {
    diagnostic.is_standalone_policy()
        || matches!(
            diagnostic.kind,
            DiagnosticKind::WorkerRateLimitUnresolved | DiagnosticKind::CheckAbstention
        )
}

pub fn format_aggregate_warning(diagnostic: &Diagnostic) -> String {
    format!(
        "queues-check: {}:{} {}",
        diagnostic.file, diagnostic.line, diagnostic.message
    )
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectReport {
    pub producers: Vec<QueueProducer>,
    pub workers: Vec<QueueWorker>,
    pub jobs: Vec<QueueJobNode>,
    pub edges: Vec<Edge>,
    pub diagnostics: Vec<Diagnostic>,
    pub check: Vec<CheckFinding>,
}

#[derive(Debug, Clone)]
pub struct InternalProducer {
    pub site: crate::extract::ProducerSite,
    pub queue: Option<QueueKey>,
    pub library: Option<crate::extract_model::QueueLibrary>,
}

#[derive(Debug, Clone)]
pub struct InternalWorker {
    pub site: crate::extract::WorkerSite,
    pub queue: Option<QueueKey>,
    pub reachable_files: HashSet<PathBuf>,
}

pub fn diagnostics<S: crate::TestScopeMatcher>(
    root: &Path,
    facts: &HashMap<PathBuf, FileFacts>,
    producers: &[InternalProducer],
    workers: &[InternalWorker],
    test_scope: &S,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (path, facts) in facts {
        let enqueue_side =
            crate::file_scope::file_in_scope(root, path, crate::QueueSide::Enqueues, test_scope);
        if enqueue_side && !test_scope.is_match(root, path) {
            out.extend(
                facts
                    .check_abstentions
                    .iter()
                    .map(|&(line, message)| (line, message, DiagnosticKind::PolicyAbstention))
                    .chain(
                        facts.debounce_ttl_abstentions.iter().map(|&line| {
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
    out.extend(
        workers
            .iter()
            .filter(|w| crate::file_scope::worker_in_scope(root, w, test_scope))
            .filter_map(|w| unresolved_worker(root, w)),
    );
    dedup_sorted(out)
}

pub fn node_name(root: &Path, job: &JobKey) -> String {
    format!("{}#{}", relative_string(root, &job.queue_file), job.job)
}

pub fn build_filter(filters: &[String]) -> anyhow::Result<Option<GlobSet>> {
    if filters.is_empty() {
        return Ok(None);
    }
    let mut builder = GlobSetBuilder::new();
    for filter in filters {
        builder.add(GlobBuilder::new(filter).literal_separator(false).build()?);
    }
    Ok(Some(builder.build()?))
}

pub fn dedup_sorted<T: Ord>(mut values: Vec<T>) -> Vec<T> {
    values.sort();
    values.dedup();
    values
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

fn unresolved_worker(root: &Path, worker: &InternalWorker) -> Option<Diagnostic> {
    worker.queue.is_none().then(|| Diagnostic {
        kind: DiagnosticKind::AnalysisNote,
        severity: Severity::Warning,
        file: relative_string(root, &worker.site.file),
        line: worker.site.line,
        message: "dynamic or unresolved queue worker".to_string(),
    })
}
