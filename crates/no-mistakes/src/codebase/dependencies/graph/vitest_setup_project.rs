/// Compact Vitest project ownership retained until test-edge traversal.
pub(crate) struct VitestSetupProject {
    pub(crate) runner: crate::codebase::test_discovery::TestRunner,
    pub(crate) config: Option<String>,
    pub(crate) scope: Option<String>,
    pub(crate) filter: crate::codebase::testing_analysis::project_filter::ProjectTestFilter,
    /// Visible files that this project's Vitest globs match, and `any_folder_tests`.
    /// These may be non-TS/JS tests, so they do not necessarily have a base graph
    /// node before lazy setup edges are materialized.
    pub(crate) tests: Vec<PathBuf>,
    /// The ones among them that no project matches. This project can own them because
    /// its `root` was not read.
    pub(crate) any_folder_tests: std::collections::BTreeSet<PathBuf>,
    pub(crate) setups: Vec<(PathBuf, VitestSetupField)>,
    pub(crate) storage_state: Option<StorageState>,
    pub(crate) module_name_mapper: Vec<crate::integration_tests::types::ModuleNameMapping>,
}

pub(crate) struct StorageState {
    pub(crate) project: Option<String>,
    pub(crate) file: PathBuf,
    pub(crate) certain: bool,
}

impl DepGraph {
    pub(crate) fn storage_state_consumers(&self, changed: &Path) -> crate::fx::PathSet {
        self.vitest_setup_projects.iter()
            .filter(|project| project.storage_state.as_ref().is_some_and(|s| s.certain && s.file == changed))
            .flat_map(|project| project.tests.iter().cloned())
            .collect()
    }

    pub(crate) fn storage_state_projects(&self) -> impl Iterator<Item = (&Option<String>, &StorageState)> {
        self.vitest_setup_projects.iter().filter_map(|project| {
            Some((&project.config, project.storage_state.as_ref()?))
        })
    }

    /// Reuse the owning project's mapped traversal with deleted candidates
    /// visible, so a surviving lower-priority replacement cannot mask deletion.
    pub(crate) fn deleted_jest_importers(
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
            if let (EdgeKind::Import, NodeId::File(test), NodeId::File(target)) =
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
