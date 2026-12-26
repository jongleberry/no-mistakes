use crate::codebase::rules;
use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig, Unanalyzable};
use anyhow::Result;
use no_mistakes_actions_engine::host::{
    ActionsRuleHost, ApplicationOrigin, FileSelection, PositionalYaml, SelectedRuleFiles,
    YamlParseError,
};
use no_mistakes_actions_engine::yaml_document::{Document, SingleDocumentError};
use no_mistakes_rule_kernel::config::analysis_policy::EffectiveRuleAnalysis;
use no_mistakes_rule_kernel::path_filter::RulePathFilter;
use no_mistakes_rule_kernel::{config_entries::ConfigEntries, finding::RuleFinding};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod selection;
mod sources;

pub struct NoMistakesActionsHost<'a> {
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub sources: &'a SourceStore,
    pub snapshot: Option<&'a VisiblePathSnapshot>,
}

impl<'a> NoMistakesActionsHost<'a> {
    pub fn new(root: &'a Path, config: &'a NoMistakesConfig, sources: &'a SourceStore) -> Self {
        Self {
            root,
            config,
            sources,
            snapshot: None,
        }
    }

    pub fn with_snapshot(
        root: &'a Path,
        config: &'a NoMistakesConfig,
        sources: &'a SourceStore,
        snapshot: &'a VisiblePathSnapshot,
    ) -> Self {
        Self {
            root,
            config,
            sources,
            snapshot: Some(snapshot),
        }
    }
}

impl ActionsRuleHost for NoMistakesActionsHost<'_> {
    fn root(&self) -> &Path {
        self.root
    }
    fn resolve_path(&self, path: &Path) -> PathBuf {
        crate::config::resolve(self.root, path)
    }
    fn rule_applications(&self, rule_id: &str) -> Vec<&RuleDef> {
        self.config.rule_applications(rule_id)
    }
    fn effective_rule_analysis(&self, rule: &RuleDef) -> Result<EffectiveRuleAnalysis> {
        self.effective_rule_analysis_impl(rule)
    }
    fn unanalyzable_override(&self) -> Option<Unanalyzable> {
        self.unanalyzable_override_impl()
    }
    fn rule_path_filter(&self, rule: &RuleDef) -> Result<RulePathFilter> {
        self.rule_path_filter_impl(rule)
    }
    fn select_rule_files(
        &self,
        rule: &RuleDef,
        all_files: &[PathBuf],
        options: FileSelection<'_>,
    ) -> Result<SelectedRuleFiles> {
        self.select_rule_files_impl(rule, all_files, options)
    }
    fn target_roots(&self, rule: &RuleDef) -> Vec<PathBuf> {
        rules::target_roots(self.root, self.config, rule)
    }
    fn allowed_by_roots_and_skip(&self, path: &Path, roots: &[PathBuf]) -> bool {
        self.allowed_by_roots_and_skip_impl(path, roots)
    }
    fn parse_yaml_path(&self, path: &Path) -> Result<Arc<serde_yaml::Value>, YamlParseError> {
        self.parse_yaml_path_impl(path)
    }
    fn parse_yaml_documents_path(&self, path: &Path) -> Result<(), String> {
        self.parse_yaml_documents_path_impl(path)
    }
    fn positional_yaml(&self, path: &Path, source: &str) -> Arc<PositionalYaml> {
        self.positional_yaml_impl(path, source)
    }
    fn parse_loaded_yaml(
        &self,
        path: &Path,
        source: &str,
        trim_bom: bool,
    ) -> Result<Arc<serde_yaml::Value>, YamlParseError> {
        self.parse_loaded_yaml_impl(path, source, trim_bom)
    }
    fn parse_loaded_positional_yaml(
        &self,
        path: &Path,
        source: &str,
    ) -> Result<Arc<Document>, SingleDocumentError> {
        self.parse_loaded_positional_yaml_impl(path, source)
    }
    fn is_workflow_path(&self, path: &Path) -> bool {
        self.is_workflow_path_impl(path)
    }
    fn workflow_in_root(&self, path: &Path) -> Result<bool, Arc<std::io::Error>> {
        self.workflow_in_root_impl(path)
    }
    fn guard_workflows(&self, paths: Vec<PathBuf>) {
        self.sources.guard_workflows(paths);
    }
    fn workflow_is_guarded(&self, path: &Path) -> bool {
        self.sources.workflow_is_guarded(path)
    }
    fn missing_allow_audit_scope_incomplete(&self) -> bool {
        self.config.missing_allow_audit_scope_incomplete
    }
    fn missing_file_findings(
        &self,
        rule: &RuleDef,
        option: &str,
        entries: &[(String, String)],
    ) -> Vec<RuleFinding> {
        self.missing_file_findings_impl(rule, option, entries)
    }
    fn suppression_index_for_path(&self, path: &Path) -> Option<Self::Index> {
        self.sources.suppressions_for_path(path)
    }
    fn suppress_with_source(&self, findings: &mut Vec<RuleFinding>, source: &str) {
        self.suppress_with_source_impl(findings, source);
    }
    fn has_disable_file_comment(&self, source: &str, rule_id: &str) -> bool {
        self.has_disable_file_comment_impl(source, rule_id)
    }
    fn skip_empty_allow_audit(&self, rule: &RuleDef, allow_empty: bool) -> bool {
        self.skip_empty_allow_audit_impl(rule, allow_empty)
    }
    fn validated_regular_path(&self, candidate: &Path) -> Option<PathBuf> {
        self.validated_regular_path_impl(candidate)
    }
    fn git_index_paths_for(&self, roots: &[PathBuf]) -> Vec<Arc<Vec<PathBuf>>> {
        self.git_index_paths_for_impl(roots)
    }
    fn tracked_analysis_paths_for(&self, roots: &[PathBuf]) -> Vec<Arc<Vec<PathBuf>>> {
        self.tracked_analysis_paths_for_impl(roots)
    }
    fn collect_config_errors(
        &self,
        config_path: Option<&Path>,
        rule_id: &str,
        collect: &(dyn Fn(&RuleDef) -> Result<BTreeSet<String>> + Sync),
        errors: &mut Vec<String>,
    ) {
        self.collect_config_errors_impl(config_path, rule_id, collect, errors);
    }
    fn trace<T>(&self, name: &str, f: impl FnOnce() -> T) -> T {
        crate::perf_trace::trace(name, f)
    }
    fn is_valid_branch_name(&self, ref_name: &str) -> bool {
        git2::Reference::is_valid_name(ref_name)
    }
    fn allow_shrink_base(&self) -> Option<&str> {
        self.config.allow_shrink_base.as_deref()
    }
    fn loaded_config_path(&self) -> Option<&Path> {
        self.config.loaded_config_path.0.as_deref()
    }
    fn explicit_config_path(&self) -> Option<&Path> {
        self.config
            .allow_shrink_explicit_config
            .then_some(self.config.loaded_config_path.0.as_deref())
            .flatten()
    }
    fn config_entries(&self, rule: &RuleDef) -> ConfigEntries {
        super::config_diagnostic::config_entries(self.root, self.config, self.sources, rule)
    }
    fn allow_item_line(&self, rule: &RuleDef, index: usize) -> usize {
        super::config_diagnostic::ConfigAnchor::resolve(
            self.root,
            self.config,
            Some(self.sources),
            rule,
        )
        .option_item_line("allow", index)
    }

    fn rule_application_origins(&self, rule_id: &str) -> Vec<ApplicationOrigin> {
        self.config.rule_application_origins(rule_id)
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
