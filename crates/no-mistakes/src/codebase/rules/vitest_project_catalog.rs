use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_outcome::{CheckFailure, CheckInputFailure};
use crate::integration_tests::runner_config::{
    with_request_sources, with_unresolved_vitest_projects,
};
use crate::integration_tests::{
    config as integration_config, project_config, types::ConfigProject, types::Framework,
};
use no_mistakes_rule_kernel::validate_options::{invalid, option};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Request-scoped Vitest projects parsed from visible config files once for
/// aggregate filesystem-rule fanout. Explicit `tests.vitest.projects` entries
/// are merged for forbidden-call roots the same way `vitest-project-mapping`
/// synthesizes ownership.
#[doc(hidden)]
pub struct PreparedVitestProjectCatalog {
    config_projects: Result<Vec<ConfigProject>, CheckInputFailure>,
    explicit_projects: Vec<ConfigProject>,
    /// Configs whose projects are not proven, with the line of the first gap.
    unresolved: BTreeMap<PathBuf, u32>,
}

/// Tells the user that a Vitest config cannot be read statically.
#[doc(hidden)]
pub const UNRESOLVED_VITEST_PROJECTS: &str = "Cannot determine all Vitest projects. Test selection may be incomplete. Use a static array of project configs or plain data without mutating initializers.";

/// Report configs a rule could not read, next to the findings it could prove.
#[doc(hidden)]
pub fn record_unresolved_vitest_projects(
    session: &AnalysisSession,
    consumer: &str,
    unresolved: &BTreeMap<PathBuf, u32>,
) {
    for (path, line) in unresolved {
        session.record_check_failure(CheckFailure {
            consumer: consumer.to_owned(),
            file: Some(path.clone()),
            property: Some("test.projects".to_owned()),
            message: format!("{}:{line}: {UNRESOLVED_VITEST_PROJECTS}", path.display()),
        });
    }
}

#[doc(hidden)]
pub fn prepare_vitest_project_catalog(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    visible_paths: &crate::codebase::ts_source::VisiblePathSnapshot,
    tsconfig_catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
) -> PreparedVitestProjectCatalog {
    let (config_projects, unresolved) = if config_projects_required(root, config) {
        let root_visible_paths = visible_paths.paths_for(root);
        let (projects, unresolved) = with_unresolved_vitest_projects(|| {
            with_request_sources(visible_paths.source_store_for(root), || {
                project_config::load_with_directory_policy(
                    root,
                    Framework::Vitest,
                    config.tests.vitest.configs.as_ref(),
                    &root_visible_paths,
                    tsconfig_catalog,
                    project_config::DirectoryPolicy::Strict,
                    &config.tests.vitest.working_directories,
                )
            })
        });
        (projects.map_err(CheckInputFailure::from_error), unresolved)
    } else {
        (Ok(Vec::new()), BTreeMap::new())
    };
    PreparedVitestProjectCatalog {
        config_projects,
        explicit_projects: explicit_vitest_projects(root, config),
        unresolved,
    }
}

impl PreparedVitestProjectCatalog {
    pub(crate) fn config_projects(&self) -> anyhow::Result<Vec<ConfigProject>> {
        self.config_projects.clone().map_err(anyhow::Error::from)
    }

    pub(crate) fn unresolved(&self) -> &BTreeMap<PathBuf, u32> {
        &self.unresolved
    }

    /// Whether `tests.vitest.projects` alone says which files this project owns.
    pub(crate) fn declares(&self, name: &str) -> bool {
        self.explicit_projects
            .iter()
            .any(|project| project.policy_name.as_deref() == Some(name))
    }

    #[doc(hidden)]
    pub fn merged_projects(&self) -> anyhow::Result<Vec<ConfigProject>> {
        Ok(merge_explicit_vitest_projects(
            self.config_projects()?,
            self.explicit_projects.clone(),
        ))
    }

    /// Reuse parsed Vitest ownership for graph-backed call policy roots. Also says
    /// whether a selected project can own more tests than its config proves.
    pub(crate) fn matching_files(
        &self,
        root: &Path,
        names: &[String],
        files: &[std::path::PathBuf],
    ) -> anyhow::Result<(Vec<std::path::PathBuf>, bool)> {
        let projects = self.merged_projects()?;
        let selected = |project: &&ConfigProject| {
            let name = project.policy_name.as_ref();
            names.is_empty() || name.is_some_and(|name| names.contains(name))
        };
        let unknown = projects
            .iter()
            .filter(selected)
            .any(|project| !project.unproven_include.is_empty());
        let files = super::runner_project_catalog::matching_catalog_files(
            root,
            &projects,
            names,
            files,
            "forbidden-calls Vitest root names an unknown project",
        )?;
        Ok((files, unknown))
    }
}

pub(crate) fn explicit_vitest_projects(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
) -> Vec<ConfigProject> {
    config
        .tests
        .vitest
        .projects
        .iter()
        .filter_map(|(project_name, policy)| {
            integration_config::configured_project(root, project_name, policy)
        })
        .collect()
}

/// The projects for `explicitProjectsOnly`, which is invalid when there are none.
pub(crate) fn required_explicit_projects(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    rule_id: &str,
) -> anyhow::Result<Vec<ConfigProject>> {
    let projects = explicit_vitest_projects(root, config);
    if projects.is_empty() {
        return Err(invalid(
            rule_id,
            option("explicitProjectsOnly"),
            "explicitProjectsOnly requires at least one tests.vitest.projects entry with include globs",
        ));
    }
    Ok(projects)
}

pub(crate) fn merge_explicit_vitest_projects(
    projects: Vec<ConfigProject>,
    explicit: Vec<ConfigProject>,
) -> Vec<ConfigProject> {
    super::runner_project_catalog::merge_explicit_projects(projects, explicit)
}

pub(crate) fn config_projects_required(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
) -> bool {
    super::runner_project_catalog::config_projects_required(
        root,
        config.tests.vitest.configs.as_ref(),
        &config.tests.vitest.projects,
    )
}

#[cfg(any(test, feature = "test-support"))]
impl PreparedVitestProjectCatalog {
    #[doc(hidden)]
    pub fn from_load_result(
        config_projects: Result<Vec<ConfigProject>, CheckInputFailure>,
    ) -> Self {
        Self {
            config_projects,
            explicit_projects: Vec::new(),
            unresolved: Default::default(),
        }
    }
}
