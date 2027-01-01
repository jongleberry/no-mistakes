use super::NoMistakesActionsHost;
use crate::codebase::rules;
use crate::codebase::ts_source::{has_disable_file_comment, yaml_error_line, SourceStore};
use anyhow::Result;
use no_mistakes_actions_engine::host::{PositionalYaml, YamlParseError};
use no_mistakes_actions_engine::yaml_document::{Document, SingleDocumentError};
use no_mistakes_rule_kernel::config::rules::{DisableDirectivePolicy, RuleDef};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::RuleSources;
use no_mistakes_rule_kernel::suppression::SuppressionSources;
use std::path::{Path, PathBuf};
use std::sync::Arc;

impl RuleSources for NoMistakesActionsHost<'_> {
    fn read_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        self.sources.read_path(path)
    }

    fn read_source_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        self.sources.read_source_path(path)
    }
}

impl SuppressionSources for NoMistakesActionsHost<'_> {
    type Index = <SourceStore as SuppressionSources>::Index;
    const ALLOW_ABSOLUTE_PATHS: bool = SourceStore::ALLOW_ABSOLUTE_PATHS;

    fn load_index(&self, root: &Path, candidate: &Path, is_absolute: bool) -> Option<Self::Index> {
        self.sources.load_index(root, candidate, is_absolute)
    }
}

impl NoMistakesActionsHost<'_> {
    pub(super) fn parse_yaml_path_impl(
        &self,
        path: &Path,
    ) -> Result<Arc<serde_yaml::Value>, YamlParseError> {
        self.sources
            .parse_yaml_path(path)
            .map_err(|err| YamlParseError {
                line: yaml_error_line(&err),
                message: err.to_string(),
            })
    }

    pub(super) fn parse_yaml_documents_path_impl(&self, path: &Path) -> Result<(), String> {
        self.sources
            .parse_yaml_documents_path(path)
            .map(|_| ())
            .map_err(|err| err.to_string())
    }

    pub(super) fn positional_yaml_impl(&self, path: &Path, source: &str) -> Arc<PositionalYaml> {
        self.sources.positional_yaml(path, source)
    }

    pub(super) fn parse_loaded_yaml_impl(
        &self,
        path: &Path,
        source: &str,
        trim_bom: bool,
    ) -> Result<Arc<serde_yaml::Value>, YamlParseError> {
        self.sources
            .parse_loaded_yaml(path, source, trim_bom)
            .map_err(|err| YamlParseError {
                line: yaml_error_line(&err),
                message: err.to_string(),
            })
    }

    pub(super) fn parse_loaded_positional_yaml_impl(
        &self,
        path: &Path,
        source: &str,
    ) -> Result<Arc<Document>, SingleDocumentError> {
        self.sources.parse_loaded_positional_yaml(path, source)
    }

    pub(super) fn suppress_with_source_impl(&self, findings: &mut Vec<RuleFinding>, source: &str) {
        rules::suppress_rule_findings_with_source(findings, source);
    }

    pub(super) fn has_disable_file_comment_impl(&self, source: &str, rule_id: &str) -> bool {
        has_disable_file_comment(source, rule_id)
    }

    pub(super) fn skip_empty_allow_audit_impl(&self, rule: &RuleDef, allow_empty: bool) -> bool {
        self.config.effective_unused_allow_policy(rule) == DisableDirectivePolicy::Ignore
            || self.config.missing_allow_audit_scope_incomplete
            || !self.sources.inventory_is_complete()
            || allow_empty
    }

    pub(super) fn validated_regular_path_impl(&self, candidate: &Path) -> Option<PathBuf> {
        self.sources.validated_regular_path(self.root, candidate)
    }

    pub(super) fn git_index_paths_for_impl(&self, roots: &[PathBuf]) -> Vec<Arc<Vec<PathBuf>>> {
        let Some(snapshot) = self.snapshot else {
            return Vec::new();
        };
        roots
            .iter()
            .filter(|target| snapshot.git_index_available_for(target))
            .map(|target| snapshot.git_index_paths_for(target))
            .collect()
    }

    pub(super) fn tracked_analysis_paths_for_impl(
        &self,
        roots: &[PathBuf],
    ) -> Vec<Arc<Vec<PathBuf>>> {
        let Some(snapshot) = self.snapshot else {
            return Vec::new();
        };
        roots
            .iter()
            .map(|target| snapshot.tracked_paths_for(target))
            .collect()
    }
}

impl no_mistakes_actions_engine::host::ContainerHost for NoMistakesActionsHost<'_> {
    fn dockerfile_document(
        &self,
        path: &Path,
        source: Arc<str>,
    ) -> Arc<crate::codebase::dockerfile_document::DockerfileDocument> {
        self.sources.dockerfile_document(path, source)
    }
}
