use std::path::{Path, PathBuf};

#[derive(Default)]
pub(in crate::impact) struct Inputs {
    pub(in crate::impact) changed_files: Vec<PathBuf>,
    pub(in crate::impact) deleted_files: Vec<PathBuf>,
    pub(in crate::impact) whole_files: Vec<PathBuf>,
    pub(in crate::impact) uncertain_files: Vec<PathBuf>,
    pub(in crate::impact) start_nodes: Vec<super::super::NodeId>,
}

impl Inputs {
    /// Uncertain dependencies can widen the listed suite without opening
    /// ordinary traversal to unlisted packages.
    pub(in crate::impact) fn record(
        &mut self,
        root: &Path,
        config: &super::super::NoMistakesConfig,
        impact: &crate::impact_graph::ImpactGraph,
        file: &Path,
        whole: bool,
    ) -> bool {
        if impact.visible_files.contains(file) {
            self.changed_files.push(file.to_owned());
        } else {
            self.deleted_files.push(file.to_owned());
        }
        let packages = &config.tests.rust.packages;
        let in_scope = packages.is_empty()
            || file.extension().is_none_or(|ext| ext != "rs")
            || impact
                .graph
                .rust_test_facts()
                .owner(file)
                .is_none_or(|owner| {
                    packages.iter().any(|package| {
                        no_mistakes_core::codebase::ts_resolver::normalize_path(
                            &no_mistakes_core::config::resolve(root, Path::new(package)),
                        ) == owner
                    })
                });
        if in_scope && whole {
            self.whole_files.push(file.to_owned());
        } else if whole && impact.graph.rust_test_facts().condition(file).is_some() {
            self.uncertain_files.push(file.to_owned());
        }
        in_scope
    }
}
