//! Delegating facade for `declared-payload-compatibility`.

use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::{file_diagnostics::AnalysisDiagnostics, finding::RuleFinding};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "declared-payload-compatibility";

/// Options for a configured declaration compatibility rule.
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeclaredPayloadCompatibilityOptions {
    #[serde(default)]
    pub contracts: Vec<DeclaredPayloadContract>,
}

/// Each producer schema must be a subset of its consumer schema.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeclaredPayloadContract {
    pub name: String,
    pub producer: DeclaredPayloadSchema,
    pub consumer: DeclaredPayloadSchema,
}

/// A root-relative visible JSON document and optional RFC 6901 pointer.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeclaredPayloadSchema {
    pub file: String,
    #[serde(default)]
    pub pointer: String,
}

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::graph_policy()
        .policy
        .declared_payload_diagnostics)(root, config, files, sources, defer_suppression)
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    check_with_files_and_sources(root, config, files, &super::source_store_for_files(files))
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    // The filesystem compatibility boundary applies suppression in its caller.
    Ok(diagnostics_with_files_and_sources(root, config, files, sources, true)?.findings)
}
