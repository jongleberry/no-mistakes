use crate::codebase::rules::{path_filter::RulePathFilter, rule_scope_files_with_roots};

#[doc(hidden)]
pub struct PlaywrightPreparationFailure {
    pub file: Option<PathBuf>,
    pub project: Option<String>,
    pub config_name: Option<String>,
    pub message: String,
    pub(crate) roots: Vec<PathBuf>,
}

impl PlaywrightPreparationFailure {
    pub(crate) fn new(
        root: &Path,
        settings: &crate::codebase::playwright_facts::Settings,
        file: Option<PathBuf>,
        project: Option<String>,
        config_name: Option<String>,
        error: anyhow::Error,
    ) -> Self {
        let roots = std::iter::once(&settings.frontend_root)
            .chain(&settings.selector_roots)
            .map(|path| {
                crate::codebase::ts_resolver::normalize_path(
                    &no_mistakes_invocation::RepoPath::resolve_os_path(root, path),
                )
            })
            .collect();
        Self {
            file,
            project,
            config_name,
            message: format!("{error:#}"),
            roots,
        }
    }

    fn matches_rule_identity(
        &self,
        config: &crate::config::v2::NoMistakesConfig,
        rule: &crate::config::v2::schema::RuleDef,
    ) -> bool {
        if !rule.tests.playwright.is_empty()
            && (self.project.is_some() || self.config_name.is_some())
            && !rule.tests.playwright.iter().any(|selected| {
                self.project.as_ref() == Some(selected)
                    || self.config_name.as_ref() == Some(selected)
            })
        {
            return false;
        }
        let binding = self
            .project
            .as_ref()
            .or(self.config_name.as_ref())
            .and_then(|project| config.tests.playwright.apps.get(project));
        rule.projects.is_empty()
            || binding
                .and_then(|binding| binding.project.as_ref())
                .is_none_or(|project| rule.projects.contains(project))
    }

    #[doc(hidden)]
    pub fn analysis_files(
        &self,
        root: &Path,
        config: &crate::config::v2::NoMistakesConfig,
        rule: &crate::config::v2::schema::RuleDef,
        files: &[PathBuf],
    ) -> anyhow::Result<Option<Vec<PathBuf>>> {
        let Some(filter) = self.affected_filter(root, config, rule, files)? else {
            return Ok(None);
        };
        let (mut scoped, _) = rule_scope_files_with_roots(root, config, rule, files);
        scoped.retain(|file| filter.is_match(file));
        Ok(Some(scoped))
    }

    #[doc(hidden)]
    pub fn affects_rule(
        &self,
        root: &Path,
        config: &crate::config::v2::NoMistakesConfig,
        rule: &crate::config::v2::schema::RuleDef,
        files: &[PathBuf],
    ) -> anyhow::Result<bool> {
        Ok(self.affected_filter(root, config, rule, files)?.is_some())
    }

    fn affected_filter(
        &self,
        root: &Path,
        config: &crate::config::v2::NoMistakesConfig,
        rule: &crate::config::v2::schema::RuleDef,
        files: &[PathBuf],
    ) -> anyhow::Result<Option<RulePathFilter>> {
        if !self.matches_rule_identity(config, rule) {
            return Ok(None);
        }
        let filter = RulePathFilter::new(root, config, rule)?;
        let affected = files.iter().any(|file| {
            self.roots.iter().any(|scope| file.starts_with(scope)) && filter.is_match(file)
        });
        Ok(affected.then_some(filter))
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "failure_tests.rs"]
mod playwright_failure_tests;
