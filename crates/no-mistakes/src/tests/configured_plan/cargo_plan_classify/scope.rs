use super::{record_pkg_trigger, CargoTriggerContext};
use crate::tests::plan::relative_path;
use no_mistakes::fx::FxHashMap;
use std::collections::BTreeMap;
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
    fn why(&self, path: &Path) -> String {
        let why = self.facts.condition(path);
        why.unwrap_or_else(|| "contains unjudgeable Cargo syntax".to_string())
    }

    /// The package and whole-suite reasons for a Rust file with no proven test.
    pub(super) fn untraced(&self, path: &Path, rel: &str) -> (String, String) {
        let global = format!("`{rel}` did not trace to a configured Cargo package");
        let reason = if self.binary.contains(rel) {
            "is used by a binary, and no integration test of its package was traced"
        } else if self.unit_only.contains(path) {
            "is reached only by unit tests, in a package with integration tests"
        } else if !self.facts.source_with_tests(path) {
            "did not trace to any specific Cargo test"
        } else {
            "did not trace to a Cargo test outside its own inline tests"
        };
        (format!("`{rel}` {reason}"), global)
    }

    /// The package and whole-suite reasons for a file Cargo cannot judge.
    pub(super) fn unjudgeable(&self, path: &Path, rel: &str) -> (String, String, bool) {
        let reason = format!("`{rel}` {}", self.why(path));
        let unowned = format!(
            "{reason}; no configured Cargo package owns it, so the configured Cargo suite is selected"
        );
        (reason, unowned, false)
    }

    /// An uncertain file that several packages compile counts for each of them.
    pub(in super::super) fn shared_triggers(
        &self,
        triggers: &mut BTreeMap<PathBuf, (String, Vec<PathBuf>)>,
    ) {
        let graph = &self.facts.workspace_deps;
        let packages = &self.view.configured_packages;
        for (file, owners) in self.facts.shared_uncertain_files() {
            let reason = format!(
                "`{}` {}; several Cargo packages compile it",
                relative_path(self.root, file),
                self.why(file)
            );
            for owner in owners {
                let dependents = graph.transitive_dependents(owner);
                if packages.is_empty() || dependents.iter().any(|dep| packages.contains(dep)) {
                    record_pkg_trigger(triggers, owner.clone(), reason.clone(), dependents);
                }
            }
        }
    }
}
