use crate::codebase::rules::github_actions_runner_policy::{
    compile_exclude_paths, workflow_selected, RULE_ID,
};
use crate::codebase::rules::path_filter::RulePathFilter;
use crate::codebase::rules::{file_allowed_by_roots_and_skip, skip_dir_set, target_roots};
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(super) struct RunnerPolicyScope {
    skip: Vec<String>,
    applications: Vec<(RulePathFilter, globset::GlobSet, Vec<PathBuf>)>,
    directory_covered: bool,
}

impl RunnerPolicyScope {
    pub(super) fn new(root: &Path, config: &NoMistakesConfig) -> Result<Self> {
        let mut applications = Vec::new();
        for rule in config.rule_applications(RULE_ID) {
            applications.push((
                RulePathFilter::new(root, config, rule)?,
                compile_exclude_paths(rule)?,
                target_roots(root, config, rule),
            ));
        }
        Ok(Self {
            skip: skip_dir_set(config)
                .into_iter()
                .map(str::to_owned)
                .collect(),
            applications,
            directory_covered: false,
        })
    }

    pub(super) fn set_directory_covered(&mut self, covered: bool) {
        self.directory_covered = covered;
    }

    pub(super) fn includes(&self, root: &Path, path: &Path) -> bool {
        let skip: HashSet<&str> = self.skip.iter().map(String::as_str).collect();
        if relative_slash_path(root, path) == ".github/workflows" {
            return self.directory_covered
                && self
                    .applications
                    .iter()
                    .any(|(_, _, roots)| file_allowed_by_roots_and_skip(root, &skip, path, roots));
        }
        self.applications.iter().any(|(filter, exclude, roots)| {
            file_allowed_by_roots_and_skip(root, &skip, path, roots)
                && filter.is_match(path)
                && workflow_selected(root, path, exclude)
        })
    }
}
