pub use crate::graph_notes::diagnostics;
use crate::source::relative_string;
use crate::types::{
    Diagnostic, DiagnosticKind, Edge, JobKey, QueueJobNode, QueueKey, QueueProducer, QueueWorker,
};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use serde::Serialize;
use std::collections::HashSet;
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
        matches!(
            self.kind,
            DiagnosticKind::PolicyAbstention
                | DiagnosticKind::PolicyNote
                | DiagnosticKind::MessengerGap
                | DiagnosticKind::KafkaGap
        )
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
    matches!(
        diagnostic.kind,
        DiagnosticKind::UnreadSource
            | DiagnosticKind::WorkerRateLimitUnresolved
            | DiagnosticKind::MessengerGap
            | DiagnosticKind::KafkaGap
            | DiagnosticKind::CheckAbstention
            | DiagnosticKind::PolicyAbstention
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

#[derive(Debug, Clone, Default)]
pub struct ProcessorTargets {
    pub literal: std::collections::HashMap<String, Vec<PathBuf>>,
    pub all: Vec<PathBuf>,
    /// Possible processor destinations for planning only, never proof of a match.
    pub uncertain: Vec<PathBuf>,
}

/// Finding-only metadata. The graph and scope checks use the original site.
#[derive(Debug, Clone, Copy, Default)]
pub enum WorkerCheck {
    #[default]
    Site,
    Call(usize),
    BrokerProduced,
}

#[derive(Debug, Clone)]
pub struct InternalWorker {
    pub check: WorkerCheck,
    pub site: crate::extract::WorkerSite,
    pub queue: Option<QueueKey>,
    pub alternative_targets: ProcessorTargets,
    pub reachable_files: HashSet<PathBuf>,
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
