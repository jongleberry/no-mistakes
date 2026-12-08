use super::workflow_selected;
use crate::codebase::rules::{
    file_allowed_by_roots_and_skip, path_filter::RulePathFilter, skip_dir_set, target_roots,
};
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rules_actions::runner_policy::options::{CompiledOptions, RequiredJobKey};
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

pub(super) struct WorkflowApplicationScope<'a> {
    root: &'a Path,
    target_roots: Vec<PathBuf>,
    skip: HashSet<&'a str>,
    filter: RulePathFilter,
}

impl<'a> WorkflowApplicationScope<'a> {
    pub(super) fn new(root: &'a Path, config: &'a NoMistakesConfig, rule: &RuleDef) -> Result<Self> {
        Ok(Self {
            root,
            target_roots: target_roots(root, config, rule),
            skip: skip_dir_set(config),
            filter: RulePathFilter::new(root, config, rule)?,
        })
    }

    fn allows_selector_path(&self, path: &Path, exclude_paths: &globset::GlobSet) -> bool {
        let rel = relative_slash_path(self.root, path);
        file_allowed_by_roots_and_skip(self.root, &self.skip, path, &self.target_roots)
            && self.filter.is_match(path)
            && !exclude_paths.is_match(rel.as_str())
    }

    pub(super) fn selects_path(&self, path: &Path, exclude_paths: &globset::GlobSet) -> bool {
        self.allows_selector_path(path, exclude_paths)
            && workflow_selected(self.root, path, exclude_paths)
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

    pub(super) fn out_of_scope_selector_workflows(&self, opts: &CompiledOptions) -> BTreeSet<String> {
        let mut workflows = BTreeSet::new();
        let implied = opts
            .required_jobs
            .keys()
            .filter_map(|key| match key {
                RequiredJobKey::WorkflowJob(wj) => Some(wj),
                RequiredJobKey::AnyWorkflow(_) => None,
            })
            .chain(opts.exact_label_jobs.values().flatten());
        for wj in implied {
            if workflows.contains(&wj.workflow) {
                continue;
            }
            let path = crate::config::resolve(self.root, Path::new(&wj.rel_path()));
            if !self.allows_selector_path(&path, &opts.exclude_paths) {
                workflows.insert(wj.workflow.clone());
            }
        }
        workflows
    }
}
