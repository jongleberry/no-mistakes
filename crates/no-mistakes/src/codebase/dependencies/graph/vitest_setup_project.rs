pub struct PlaywrightSetup {
    pub name: Option<String>,
    pub dependencies: Vec<Option<String>>,
    #[doc(hidden)]
    pub patterns: Option<crate::codebase::playwright_facts::test_patterns::PatternOptions>,
    pub certain: bool,
}
/// Compact Vitest project ownership retained until test-edge traversal.
pub struct VitestSetupProject {
    pub(crate) playwright_setup: Option<PlaywrightSetup>,
    #[doc(hidden)]
    pub runner: crate::codebase::test_discovery::TestRunner,
    pub config: Option<String>,
    #[doc(hidden)]
    pub scope: Option<String>,
    #[doc(hidden)]
    pub filter: crate::codebase::testing_analysis::project_filter::ProjectTestFilter,
    /// Visible glob matches, linked tests matched by written path, and `any_folder_tests`.
    /// May be non-TS/JS tests without a base graph node before lazy setup edges materialize.
    pub tests: Vec<PathBuf>,
    /// Tests this project could own because its `root` or `testDir` was unreadable.
    /// For Playwright, other projects can also match these tests.
    pub any_folder_tests: std::collections::BTreeSet<PathBuf>,
    #[doc(hidden)]
    pub setups: Vec<(PathBuf, VitestSetupField)>,
    pub(crate) storage_state: Option<Vec<StorageState>>,
    pub runner_project: Option<String>,
    #[doc(hidden)]
    pub needs_confirmation: bool,
    pub(crate) module_name_mapper: Vec<crate::integration_tests::test_config::jest::mapper::BoundMapper>,
    pub(crate) alias_replacements: Vec<(usize, no_mistakes_testing_engine::vitest_project_merge::AliasReplacement)>,
    pub(crate) linked_tests: BTreeMap<PathBuf, (String, Vec<PathBuf>)>,
    /// Per-file `@jest-environment` resolution that differs from the project's
    /// own conditions. Unlisted tests resolve with the project default.
    pub(crate) jest_docblock: Option<JestDocblockProjection>,
}

pub(crate) struct JestDocblockProjection {
    /// Distinct effective resolvers of docblock-overridden tests.
    pub resolvers: Vec<std::sync::Arc<crate::codebase::workspace_resolution::VitestResolver>>,
    /// Test file to its index in `resolvers`.
    pub assignments: BTreeMap<PathBuf, usize>,
    /// Tests whose docblock environment or options Jest could not run, with
    /// the docblock line. Their resolution keeps every conditional target.
    pub invalid: Vec<(PathBuf, u32)>,
}
impl VitestSetupProject {
    fn setups_for<'a>(&'a self, relative: &'a str) -> impl Iterator<Item = &'a (PathBuf, VitestSetupField)> {
        self.setups.iter().filter(move |(_, field)| self.filter.uses_setup(relative, *field))
    }
    fn owns_setup(&self, relative: &str, test: &Path) -> bool {
        self.matches_setup(relative)
            || self.linked_tests.contains_key(test)
            || (self.runner != crate::codebase::test_discovery::TestRunner::Playwright
                && self.any_folder_tests.contains(test))
    }
    pub fn matches_setup(&self, relative: &str) -> bool {
        self.filter.is_match(relative)
            && (!self.needs_confirmation || self.filter.matches_after_fallback(relative))
    }
}
pub struct StorageState {
    pub project: Option<String>,
    pub file: PathBuf,
    pub certain: bool,
    // A configured plan can suppress the graph edge without weakening the evidence.
    pub(crate) projected_by_target: bool,
}
impl DepGraph {
    pub fn is_playwright_prerequisite(&self, file: &Path) -> bool {
        self.playwright_setup_projects().next().is_some()
            && self.dependents_of_node(&NodeId::file(file)).is_some_and(|edges| {
                edges.iter().any(|(_, kind)| *kind == EdgeKind::PlaywrightProjectDependency)
            })
    }
    pub fn playwright_setup_projects(&self) -> impl Iterator<Item = (&VitestSetupProject, &PlaywrightSetup)> {
        self.vitest_setup_projects.iter().filter_map(|project| {
            Some((project, project.playwright_setup.as_ref()?))
        })
    }
    fn append_playwright_setup_edges(&self, owners: &[Vec<PathBuf>], edges: &mut Vec<CanonicalEdge<NodeId, EdgeKind>>) {
        let projects = self.vitest_setup_projects.iter().zip(owners).filter_map(|(project, tests)| {
            let setup = project.playwright_setup.as_ref()?;
            Some((project, setup, tests))
        });
        let mut prerequisites = BTreeMap::new();
        for (project, setup, tests) in projects.clone() {
            if let Some(name) = &setup.name {
                prerequisites.entry((&project.config, name))
                    .or_insert_with(Vec::new).push((setup, tests));
            }
        }
        for (project, setup, tests) in projects {
            // Both endpoint lists already passed owns_setup per file. An
            // unreadable alternative cannot undo a confirmed literal match.
            if tests.is_empty() {
                continue;
            }
            let mut pending = setup.dependencies.iter().flatten().collect::<Vec<_>>();
            let mut seen = BTreeSet::new();
            let mut files = BTreeSet::new();
            while let Some(name) = pending.pop() {
                if !seen.insert(name) {
                    continue;
                }
                let key = (&project.config, name);
                for (prerequisite, matches) in prerequisites.get(&key).into_iter().flatten() {
                    if matches.is_empty() {
                        // A literal chain still runs even when this step has
                        // no confirmed files to represent it in the graph.
                        pending.extend(prerequisite.dependencies.iter().flatten());
                    } else {
                        files.extend(matches.iter());
                    }
                }
            }
            for test in tests {
                for &file in &files {
                    if test == file {
                        continue;
                    }
                    edges.push(CanonicalEdge::new(
                        NodeId::file(test),
                        NodeId::file(file),
                        EdgeKind::PlaywrightProjectDependency,
                    ));
                }
            }
        }
    }

    // In a configured plan these reads are projected with target provenance.
    // They must not hide an independent, longer path to a shared spec in BFS.
    #[doc(hidden)]
    pub fn project_storage_by_target(&mut self) {
        for state in self.vitest_setup_projects.iter_mut().filter_map(|p| p.storage_state.as_mut()).flatten() {
            state.projected_by_target = true;
        }
    }

    pub fn storage_state_projects(&self) -> impl Iterator<Item = (&VitestSetupProject, &StorageState)> {
        self.vitest_setup_projects.iter().flat_map(|project| {
            project.storage_state.iter().flatten().map(move |state| (project, state))
        })
    }

    #[doc(hidden)]
    pub fn possible_playwright_hooks(&self) -> impl Iterator<Item = &VitestSetupProject> {
        self.vitest_setup_projects.iter().filter(|project| {
            project.runner == crate::codebase::test_discovery::TestRunner::Playwright
                && (project.needs_confirmation || !project.any_folder_tests.is_empty())
                && !project.setups.is_empty()
        })
    }

    pub fn unconfirmed_playwright_tests<'a>(&'a self, project: &'a VitestSetupProject) -> impl Iterator<Item = &'a PathBuf> {
        project.tests.iter().filter(move |test| {
            let relative = crate::codebase::ts_source::relative_slash_path(&self.root, test);
            if project.matches_setup(&relative) {
                return false;
            }
            !self.has_nested_playwright_owner(project, test)
        })
    }

    /// Planning may include an uncertain read. Keep these candidates out of
    /// canonical adjacency and apply the same nested project ownership rule.
    #[doc(hidden)]
    pub fn possible_storage_tests<'a>(&'a self, file: &'a Path) -> impl Iterator<Item = (&'a PathBuf, bool)> {
        self.vitest_setup_projects.iter().filter(move |project| {
            project.storage_state.iter().flatten().any(|s| s.file == file && (!s.certain || project.needs_confirmation))
        }).flat_map(move |project| project.tests.iter().filter_map(move |test| {
            let relative = crate::codebase::ts_source::relative_slash_path(&self.root, test);
            if project.matches_setup(&relative) && project.storage_state.iter().flatten().any(|s| s.certain && s.file == file) {
                return None;
            }
            (!self.has_nested_playwright_owner(project, test)).then(|| (test, project.any_folder_tests.contains(test)))
        }))
    }

    /// Reuse the owning project's mapped traversal with deleted candidates
    /// visible, so a surviving lower-priority replacement cannot mask deletion.
    #[doc(hidden)]
    pub fn deleted_jest_importers(
        &self,
        deleted: &std::collections::BTreeSet<PathBuf>,
        importers: &mut std::collections::BTreeMap<PathBuf, std::collections::BTreeSet<PathBuf>>,
    ) {
        if deleted.is_empty()
            || !self
                .vitest_setup_projects
                .iter()
                .any(|p| !p.module_name_mapper.is_empty())
        {
            return;
        }
        for edge in self.materialize_vitest_setup_edges(Some(deleted)) {
            if let (EdgeKind::Import | EdgeKind::Resource, NodeId::File(test), NodeId::File(target)) =
                (edge.kind, edge.from, edge.to)
            {
                if deleted.contains::<Path>(&target) {
                    importers
                        .entry(target.to_path_buf())
                        .or_default()
                        .insert(test.to_path_buf());
                }
            }
        }
    }
}

include!("vitest_setup_linked.rs");
include!("alias_resource_edges.rs");
