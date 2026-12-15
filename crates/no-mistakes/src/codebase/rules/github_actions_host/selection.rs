use super::NoMistakesActionsHost;
use crate::codebase::rules::{self, allow_audit, path_filter, validate_options};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, Unanalyzable};
use anyhow::Result;
use no_mistakes_rule_kernel::config::analysis_policy::EffectiveRuleAnalysis;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::path_filter::RulePathFilter;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

impl NoMistakesActionsHost<'_> {
    pub(super) fn effective_rule_analysis_impl(
        &self,
        rule: &RuleDef,
    ) -> Result<EffectiveRuleAnalysis> {
        self.config.effective_rule_analysis(rule)
    }

    pub(super) fn unanalyzable_override_impl(&self) -> Option<Unanalyzable> {
        self.config.unanalyzable
    }

    pub(super) fn rule_path_filter_impl(&self, rule: &RuleDef) -> Result<RulePathFilter> {
        Ok(path_filter::RulePathFilter::new(self.root, self.config, rule)?.into_kernel())
    }

    pub(super) fn filter_rule_files_impl(
        &self,
        rule: &RuleDef,
        files: &[PathBuf],
    ) -> Result<Vec<PathBuf>> {
        path_filter::filter_rule_files(self.root, self.config, rule, files)
    }

    pub(super) fn selected_rule_files_impl(
        &self,
        rule: &RuleDef,
        all_files: &[PathBuf],
    ) -> Result<Vec<PathBuf>> {
        rules::selected_rule_files(self.root, self.config, rule, all_files)
    }

    pub(super) fn selected_rule_files_with_roots_impl(
        &self,
        rule: &RuleDef,
        all_files: &[PathBuf],
    ) -> Result<(Vec<PathBuf>, Vec<PathBuf>)> {
        rules::selected_rule_files_with_roots(self.root, self.config, rule, all_files)
    }

    pub(super) fn selected_rule_files_with_roots_and_sources_impl(
        &self,
        rule: &RuleDef,
        all_files: &[PathBuf],
    ) -> Result<(Vec<PathBuf>, Vec<PathBuf>)> {
        rules::selected_rule_files_with_roots_and_sources(
            self.root,
            self.config,
            rule,
            all_files,
            self.sources,
        )
    }

    pub(super) fn selected_rule_files_matching_with_sources_impl(
        &self,
        rule: &RuleDef,
        all_files: &[PathBuf],
        matches: &(dyn Fn(&Path) -> bool + Sync),
    ) -> Result<Vec<PathBuf>> {
        rules::selected_rule_files_matching_with_sources(
            self.root,
            self.config,
            rule,
            all_files,
            self.sources,
            matches,
        )
    }

    pub(super) fn allowed_by_roots_and_skip_impl(&self, path: &Path, roots: &[PathBuf]) -> bool {
        let skip = rules::skip_dir_set(self.config);
        rules::file_allowed_by_roots_and_skip(self.root, &skip, path, roots)
    }

    pub(super) fn is_workflow_path_impl(&self, path: &Path) -> bool {
        SourceStore::is_workflow_path(self.root, path)
    }

    pub(super) fn workflow_in_root_impl(&self, path: &Path) -> Result<bool, Arc<std::io::Error>> {
        self.sources.workflow_in_root(self.root, path)
    }

    pub(super) fn missing_file_findings_impl(
        &self,
        rule: &RuleDef,
        option: &str,
        entries: &[(String, String)],
    ) -> Vec<RuleFinding> {
        allow_audit::missing_file_findings(
            self.root,
            self.config,
            rule,
            self.sources,
            option,
            entries.iter().cloned(),
        )
    }

    pub(super) fn collect_config_errors_impl(
        &self,
        config_path: Option<&Path>,
        rule_id: &str,
        collect: &(dyn Fn(&RuleDef) -> Result<BTreeSet<String>> + Sync),
        errors: &mut Vec<String>,
    ) {
        validate_options::collect_config_errors(
            self.root,
            config_path,
            self.config,
            rule_id,
            |_, _, rule| collect(rule),
            errors,
        );
    }
}
