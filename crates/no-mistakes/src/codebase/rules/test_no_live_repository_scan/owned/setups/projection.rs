use super::*;
use crate::codebase::dependencies::graph::DepGraph;
use crate::codebase::rules::runtime_aliases;

impl ConfiguredSetups {
    pub(in crate::codebase::rules::test_no_live_repository_scan) fn project(
        mut self,
        graph: &DepGraph,
    ) -> Self {
        let policies: Vec<_> = self.projects.iter().map(|p| p.aliases.clone()).collect();
        self.runtime = if self.known {
            runtime_aliases::project(graph, &policies)
        } else {
            Some(std::sync::Arc::new(graph.project_test_runtime(|_, _| None)))
        };
        self
    }

    pub(in crate::codebase::rules::test_no_live_repository_scan) fn report_gaps(
        &self,
        files: &FxHashSet<PathBuf>,
        diagnostics: &mut no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics,
        policy: crate::config::v2::Unanalyzable,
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
        let relative = crate::codebase::ts_source::relative_slash_path(&self.root, file);
        self.projects
            .iter()
            .filter(|project| project.filter.is_match(&relative))
            .flat_map(|project| project.setups.clone())
            .collect()
    }
}
