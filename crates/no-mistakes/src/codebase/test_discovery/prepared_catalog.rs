impl PreparedTestProjects {
    pub(super) fn discovery_files(&self) -> &[PathBuf] {
        &self.discovery_files
    }

    /// Whether `runner` was requested, also when its configuration failed.
    #[doc(hidden)]
    pub fn is_prepared(&self, runner: TestRunner) -> bool {
        self.projects.contains_key(&runner)
    }

    fn requested_projects(&self, runner: TestRunner) -> Option<Result<Vec<ConfigProject>>> {
        self.projects
            .get(&runner)
            .cloned()
            .map(|projects| projects.map_err(anyhow::Error::msg))
    }

    fn projects_if_prepared(&self, runner: TestRunner) -> Option<Vec<ConfigProject>> {
        if runner == TestRunner::Playwright && self.reserved_playwright.is_some() {
            return self.reserved_playwright.clone();
        }
        self.projects
            .get(&runner)
            .and_then(|projects| projects.as_ref().ok())
            .cloned()
    }

    /// Return the runner projects already parsed for this request. This is a
    /// catalog view only: callers must not cause a second runner-config parse.
    #[doc(hidden)]
    pub fn requested_runner_projects(
        &self,
        runner: TestRunner,
    ) -> Result<Vec<crate::codebase::test_discovery::PreparedRunnerProject>> {
        self.requested_projects(runner)
            .transpose()?
            .ok_or_else(|| anyhow::anyhow!("{} runner projects were not prepared", runner.as_str()))
            .map(|projects| {
                projects
                    .into_iter()
                    .map(|project| crate::codebase::test_discovery::PreparedRunnerProject {
                        config: project.config,
                        runner_project_arg: project.runner_project_arg,
                    })
                    .collect()
            })
    }

    /// Project declared slots from the already-selected runner catalog.
    /// No fallback parsing: an unrequested runner and a failed parse stay errors.
    #[doc(hidden)]
    pub fn requested_runner_deadlines(
        &self,
        runner: TestRunner,
    ) -> Result<Vec<crate::integration_tests::ProjectDeadlineEvidence>> {
        self.requested_projects(runner).transpose()?
            .ok_or_else(|| anyhow::anyhow!("{} runner projects were not prepared", runner.as_str()))
            .map(|projects| projects.iter().map(|project| {
                crate::integration_tests::runner_config::deadline_evidence::project_evidence(&self.root, project)
            }).collect())
    }

    #[doc(hidden)]
    pub fn project_filters(&self) -> Vec<(TestRunner, ProjectTestFilter)> {
        let mut filters: Vec<_> = self
            .projects
            .iter()
            .filter_map(|(runner, projects)| {
                projects.as_ref().ok().map(|projects| (*runner, projects))
            })
            .flat_map(|(runner, projects)| {
                projects
                    .iter()
                    .filter(|project| project.directory_fallback.is_none())
                    .flat_map(move |project| classification_filters(runner, project))
                    .map(move |filter| (runner, filter))
            })
            .collect();
        if !self.linked_discovery_tests.is_empty() {
            filters.extend(linked_discovery::linked_test_filters(
                &self.root,
                &self.linked_discovery_tests,
            ));
        }
        filters
    }

    #[doc(hidden)]
    pub fn graph_facts(&self) -> &crate::codebase::ts_source::facts::TsFactMap {
        &self.graph_facts
    }

    #[doc(hidden)]
    pub fn graph_route_occurrences(&self) -> &BTreeMap<PathBuf, Vec<crate::codebase::playwright_facts::integration::RouteOccurrence>> {
        &self.graph_route_occurrences
    }

    /// Parsed runner projects retained for request-scoped graph features.
    /// Callers must not fall back to reparsing configuration when this returns
    /// `None`; the runner was simply not requested for this invocation.
    #[doc(hidden)]
    pub fn prepared_projects(&self, runner: TestRunner) -> Option<&[ConfigProject]> {
        self.projects
            .get(&runner)
            .and_then(|projects| projects.as_ref().ok())
            .map(Vec::as_slice)
    }

    #[doc(hidden)]
    pub fn match_changed_dotnet_copies(
        &mut self,
        changed: &[PathBuf],
        config: &NoMistakesConfig,
        sources: &crate::codebase::ts_source::SourceStore,
        dotnet_plan: bool,
    ) {
        if let Some(facts) = &mut self.dotnet_facts {
            if dotnet_plan
                && config.tests.dotnet.projects.is_empty()
                && config.tests.dotnet.solutions.is_empty()
            {
                facts.discover_copy_owners(&self.discovery_files, changed, sources, |file| {
                    let rel = crate::codebase::ts_source::relative_slash_path(&self.root, file);
                    fallback_runner_match(TestRunner::Dotnet, &rel)
                });
                return;
            }
            for project in facts.projects.values_mut() {
                project.match_changed_copies(changed, sources);
            }
        }
    }

    #[doc(hidden)]
    pub fn dotnet_facts(&self) -> Option<&crate::codebase::dotnet::DotnetFactMap> {
        self.dotnet_facts.as_ref()
    }

    #[doc(hidden)]
    pub fn swift_facts(&self) -> Option<&crate::codebase::swift::SwiftFactMap> {
        self.swift_facts.as_ref()
    }

    #[doc(hidden)]
    pub fn tsconfig_candidate_roots(&self, root: &Path) -> Vec<PathBuf> {
        let mut roots = self
            .projects
            .values()
            .filter_map(|projects| projects.as_ref().ok())
            .flat_map(|projects| projects.iter())
            .flat_map(|project| {
                let scope = project
                    .scope
                    .as_deref()
                    .map(|scope| crate::config::resolve(root, Path::new(scope)));
                let config_dir = project
                    .config
                    .as_deref()
                    .map(|config| crate::config::resolve(root, Path::new(config)))
                    .and_then(|config| config.parent().map(Path::to_path_buf));
                scope.into_iter().chain(config_dir)
            })
            .collect::<Vec<_>>();
        roots.sort();
        roots.dedup();
        roots
    }
}

/// Reuse the preliminary request catalog unless runner preparation discovered
/// a genuinely new automatic-catalog root.
#[doc(hidden)]
pub fn reuse_or_rebuild_prepared_catalog(
    preliminary: std::sync::Arc<crate::codebase::ts_resolver::TsConfigCatalog>,
    preliminary_roots: &[PathBuf],
    final_roots: &mut Vec<PathBuf>,
    rebuild: impl FnOnce(
        &[PathBuf],
    ) -> std::sync::Arc<crate::codebase::ts_resolver::TsConfigCatalog>,
) -> std::sync::Arc<crate::codebase::ts_resolver::TsConfigCatalog> {
    let mut preliminary_roots = preliminary_roots
        .iter()
        .map(|root| crate::codebase::ts_resolver::normalize_path(root))
        .collect::<Vec<_>>();
    preliminary_roots.sort();
    preliminary_roots.dedup();
    for root in final_roots.iter_mut() {
        *root = crate::codebase::ts_resolver::normalize_path(root);
    }
    final_roots.sort();
    final_roots.dedup();

    if preliminary.is_forced() || *final_roots == preliminary_roots {
        preliminary
    } else {
        rebuild(final_roots)
    }
}
