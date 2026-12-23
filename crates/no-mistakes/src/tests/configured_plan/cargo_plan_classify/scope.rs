use super::{CargoPlanView, CargoTriggerContext};
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use no_mistakes::fx::FxHashMap;
use std::path::{Path, PathBuf};

impl CargoTriggerContext<'_> {
    // A virtual manifest inherits a directory owner, but declares no package.
    pub(super) fn nested_workspace(&self, path: &Path, owner: Option<&Path>) -> bool {
        !self.view.workspace_config_fallback
            && self
                .facts
                .workspace_deps
                .empty_virtual_workspaces
                .contains(path)
            && owner.is_some_and(|dir| path.parent() != Some(dir))
    }

    pub(in super::super) fn uncertain_readers(&self) -> impl Iterator<Item = &PathBuf> {
        let packages = &self.view.configured_packages;
        let graph = &self.facts.workspace_deps;
        let mut reachable = FxHashMap::default();
        // Only synthetic triggers can be skipped. Resolve the real owner before
        // applying configuration, and retain unknown or ambiguous readers.
        self.facts
            .unresolved_fixture_readers
            .iter()
            .filter(move |file| {
                self.facts.owner(file).is_none_or(|dir| {
                    *reachable.entry(dir).or_insert_with(|| {
                        graph.dependency_overrides
                            || packages.is_empty()
                            || packages.contains(dir)
                            || !graph.packages.contains_key(dir)
                            || graph
                                .transitive_dependents(dir)
                                .iter()
                                .any(|dep| packages.contains(dep))
                    })
                })
            })
    }
}

/// The package a file sits in, whether or not the plan configures it.
pub(in super::super) fn crate_owner(facts: &RustTestFacts, path: &Path) -> Option<PathBuf> {
    facts.owner(path).map(Path::to_path_buf).or_else(|| {
        path.ancestors()
            .skip(1)
            .find(|a| facts.workspace_deps.packages.contains_key(*a))
            .map(Path::to_path_buf)
    })
}

pub(in super::super) fn reaches_configured(
    facts: &RustTestFacts,
    view: &CargoPlanView,
    dir: &Path,
) -> bool {
    let packages = &view.configured_packages;
    packages.is_empty()
        || facts
            .workspace_deps
            .transitive_dependents(dir)
            .iter()
            .any(|dep| packages.contains(dep))
}
