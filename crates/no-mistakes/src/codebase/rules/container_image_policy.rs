use super::github_actions_host::NoMistakesActionsHost;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::{file_diagnostics::AnalysisDiagnostics, finding::RuleFinding};
pub(crate) use no_mistakes_rules_actions::container_image_policy::validate_rule;
pub use no_mistakes_rules_actions::container_image_policy::RULE_ID;
use no_mistakes_rules_actions::container_image_policy::{
    evaluate, ContainerHost, DockerfileDocument,
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

impl ContainerHost for NoMistakesActionsHost<'_> {
    fn dockerfile_document(&self, path: &Path, source: Arc<str>) -> Arc<DockerfileDocument> {
        self.sources.dockerfile_document(path, source)
    }
}

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    super::check_sourced_standalone(&root, config, check_with_files)
}

super::diagnostic_source_rule_entrypoints!();

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    evaluate(
        &NoMistakesActionsHost::new(root, config, sources),
        files,
        defer_suppression,
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
