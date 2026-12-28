use super::super::super::Resolution;
use super::{ConfiguredSetups, FxHashSet, Path, PathBuf};
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::codebase::dependencies::graph::NodeId;
use no_mistakes_core::codebase::rules::runtime_aliases;
use no_mistakes_core::codebase::ts_resolver::ScopedImportResolver;
use std::collections::BTreeMap;

impl ConfiguredSetups {
    /// Tests from disjoint projects must never borrow one another's aliases or setups.
    pub(in crate::registration::testing::live_scan) fn groups(
        self,
        graph: &DepGraph,
        resolution: &Resolution<'_>,
        graph_files: &[PathBuf],
        roots: Vec<(PathBuf, NodeId)>,
        files: Vec<PathBuf>,
    ) -> Vec<(Self, Vec<NodeId>, Vec<PathBuf>)> {
        if !self
            .projects
            .iter()
            .any(|project| project.aliases.configured())
        {
            let mut setups = self;
            if !setups.known {
                setups.runtime = Some(std::sync::Arc::new(
                    graph.project_test_runtime(|_, _, _| None),
                ));
            }
            if files.len() < 2 {
                return vec![(
                    setups,
                    roots.into_iter().map(|(_, node)| node).collect(),
                    files,
                )];
            }
            return setups.split_mocks(graph, &roots, files);
        }
        let resolver = resolution.catalog.map(|catalog| {
            let visible = graph_files
                .iter()
                .cloned()
                .collect::<no_mistakes_core::fx::PathSet>();
            match resolution.session {
                Some(session) => ScopedImportResolver::new_in_session(catalog, &visible, session),
                None => ScopedImportResolver::from_visible(catalog, &visible),
            }
        });
        let mut groups = BTreeMap::<Vec<usize>, Vec<PathBuf>>::new();
        for file in files {
            let relative =
                no_mistakes_core::codebase::ts_source::relative_slash_path(&self.root, &file);
            let selected = self
                .projects
                .iter()
                .enumerate()
                .filter_map(|(i, project)| project.filter.is_match(&relative).then_some(i))
                .collect();
            groups.entry(selected).or_default().push(file);
        }
        groups
            .into_iter()
            .flat_map(|(selected, files)| {
                let mut setups = self.clone();
                setups.projects = selected.iter().map(|&i| self.projects[i].clone()).collect();
                let policies = setups
                    .projects
                    .iter()
                    .map(|p| p.aliases.clone())
                    .collect::<Vec<_>>();
                setups.runtime = runtime_aliases::project(graph, &policies, resolver.as_ref());
                setups.split_mocks(graph, &roots, files)
            })
            .collect()
    }

    // An unmocked import in another test cannot make a mocked call execute.
    fn split_mocks(
        self,
        graph: &DepGraph,
        roots: &[(PathBuf, NodeId)],
        files: Vec<PathBuf>,
    ) -> Vec<(Self, Vec<NodeId>, Vec<PathBuf>)> {
        let runtime = self
            .runtime
            .as_deref()
            .unwrap_or_else(|| graph.test_runtime_overlay());
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        for file in files {
            groups
                .entry(graph.mocked_runtime_entries(&file, runtime))
                .or_default()
                .push(file);
        }
        groups
            .into_values()
            .map(|files| {
                let membership: FxHashSet<_> = files.iter().map(PathBuf::as_path).collect();
                let nodes = roots
                    .iter()
                    .filter(|(file, _)| membership.contains(file.as_path()))
                    .map(|(_, node)| node.clone())
                    .collect();
                (self.clone(), nodes, files)
            })
            .collect()
    }

    pub(in crate::registration::testing::live_scan) fn report_gaps(
        &self,
        files: &FxHashSet<PathBuf>,
        diagnostics: &mut no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics,
        policy: no_mistakes_core::config::v2::Unanalyzable,
    ) {
        if let Some(runtime) = &self.runtime {
            for file in runtime.uncertain.intersection(files) {
                diagnostics.unanalyzable(
                    policy,
                    runtime_aliases::finding(&self.root, super::super::super::RULE_ID, file),
                );
            }
        }
    }

    pub(in super::super) fn setup_files_for(&self, file: &Path) -> Vec<PathBuf> {
        let relative = no_mistakes_core::codebase::ts_source::relative_slash_path(&self.root, file);
        self.projects
            .iter()
            .filter(|project| project.filter.is_match(&relative))
            .flat_map(|project| project.setups.clone())
            .collect()
    }
}
