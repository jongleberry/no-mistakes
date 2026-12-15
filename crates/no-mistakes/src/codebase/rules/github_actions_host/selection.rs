use super::NoMistakesActionsHost;
use crate::codebase::rules::{self, allow_audit, path_filter, validate_options};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, Unanalyzable};
use anyhow::Result;
use no_mistakes_rule_kernel::config::analysis_policy::EffectiveRuleAnalysis;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::path_filter::RulePathFilter;
use no_mistakes_rules_actions::rules::host::{FileSelection, SelectedRuleFiles};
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

    pub(super) fn select_rule_files_impl(
        &self,
        rule: &RuleDef,
        all_files: &[PathBuf],
        options: FileSelection<'_>,
    ) -> Result<SelectedRuleFiles> {
        let (mut files, roots) = if options.use_sources {
            rules::selected_rule_files_with_roots_and_sources(
                self.root,
                self.config,
                rule,
                all_files,
                self.sources,
            )?
        } else {
            rules::selected_rule_files_with_roots(self.root, self.config, rule, all_files)?
        };
        if let Some(matches) = options.predicate {
            files.retain(|path| matches(path));
        }
        Ok(SelectedRuleFiles { files, roots })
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
