use crate::codebase::rules::github_actions_runner_policy::{
    compile_exclude_paths, workflow_selected, RULE_ID,
};
use crate::codebase::rules::path_filter::RulePathFilter;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::path::Path;

pub(super) struct RunnerPolicyScope(Vec<(RulePathFilter, globset::GlobSet)>);

impl RunnerPolicyScope {
    pub(super) fn new(root: &Path, config: &NoMistakesConfig) -> Result<Self> {
        let mut applications = Vec::new();
        for rule in config.rule_applications(RULE_ID) {
            applications.push((
                RulePathFilter::new(root, config, rule)?,
                compile_exclude_paths(rule)?,
            ));
        }
        Ok(Self(applications))
    }

    pub(super) fn includes(&self, root: &Path, path: &Path) -> bool {
        self.0.iter().any(|(filter, exclude)| {
            filter.is_match(path) && workflow_selected(root, path, exclude)
        })
    }
}
