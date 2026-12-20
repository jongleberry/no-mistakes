use super::super::host::ActionsRuleHost;
use super::workflow_selected;
use crate::runner_policy::options::{CompiledOptions, RequiredJobKey};
use anyhow::Result;
use no_mistakes_rule_kernel::config::rules::RuleDef;
use no_mistakes_rule_kernel::path_filter::RulePathFilter;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) struct WorkflowApplicationScope<'a, H> {
    host: &'a H,
    target_roots: Vec<PathBuf>,
    filter: RulePathFilter,
}

impl<'a, H: ActionsRuleHost> WorkflowApplicationScope<'a, H> {
    pub(super) fn new(host: &'a H, rule: &RuleDef) -> Result<Self> {
        Ok(Self {
            host,
            target_roots: host.target_roots(rule),
            filter: host.rule_path_filter(rule)?,
        })
    }

    fn allows_selector_path(&self, path: &Path, exclude_paths: &globset::GlobSet) -> bool {
        let rel = relative_slash_path(self.host.root(), path);
        self.host
            .allowed_by_roots_and_skip(path, &self.target_roots)
            && self.filter.is_match(path)
            && !exclude_paths.is_match(rel.as_str())
    }

    pub(super) fn selects_path(&self, path: &Path, exclude_paths: &globset::GlobSet) -> bool {
        self.allows_selector_path(path, exclude_paths)
            && workflow_selected(self.host, path, exclude_paths)
    }

    pub(super) fn selected_paths(
        &self,
        files: &[PathBuf],
        opts: &CompiledOptions,
    ) -> BTreeSet<PathBuf> {
        files
            .iter()
            .filter(|path| self.selects_path(path, &opts.exclude_paths))
            .cloned()
            .collect()
    }

    pub(super) fn out_of_scope_selector_workflows(
        &self,
        opts: &CompiledOptions,
    ) -> BTreeSet<String> {
        let mut workflows = BTreeSet::new();
        for wj in selectors(opts) {
            if workflows.contains(&wj.workflow) {
                continue;
            }
            let path = self.host.resolve_path(Path::new(&wj.rel_path()));
            if !self.allows_selector_path(&path, &opts.exclude_paths) {
                workflows.insert(wj.workflow.clone());
            }
        }
        workflows
    }
}

fn selectors(
    opts: &CompiledOptions,
) -> impl Iterator<Item = &crate::runner_policy::options::WorkflowJob> {
    opts.required_jobs
        .keys()
        .filter_map(|key| match key {
            RequiredJobKey::WorkflowJob(wj) => Some(wj),
            RequiredJobKey::AnyWorkflow(_) => None,
        })
        .chain(opts.exact_label_jobs.values().flatten())
}

/// Include missing workflows whose required jobs would be diagnosed without an exclusion.
pub fn selector_paths(host: &impl ActionsRuleHost, rule: &RuleDef) -> Result<Vec<PathBuf>> {
    let opts = super::compile(rule.strict_rule_options()?)?;
    let scope = WorkflowApplicationScope::new(host, rule)?;
    Ok(selectors(&opts)
        .map(|job| host.resolve_path(Path::new(&job.rel_path())))
        .filter(|path| scope.allows_selector_path(path, &opts.exclude_paths))
        .collect())
}
