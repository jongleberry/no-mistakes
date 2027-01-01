use super::{record_pkg_trigger, test_belongs_to_packages, CargoTriggerContext};
use no_mistakes_core::fx::FxHashMap;
use no_mistakes_core::tests::plan::relative_path;
use no_mistakes_core::tests::SelectedTest;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

impl CargoTriggerContext<'_> {
    // A virtual manifest inherits a directory owner, but declares no package.
    pub fn nested_workspace(&self, path: &Path, owner: Option<&Path>) -> bool {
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
    pub fn untraced(&self, path: &Path, rel: &str) -> (String, String) {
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

    /// What Cargo cannot judge about a file.
    pub fn unjudgeable(&self, path: &Path, rel: &str) -> String {
        format!("`{rel}` {}", self.why(path))
    }

    pub fn untraced_fixture(&self, match_rel: &str, real_rel: &str) -> bool {
        match_rel
            .split('/')
            .any(|segment| matches!(segment, "test-cases" | "fixtures"))
            && !self.traced.contains(real_rel)
    }

    // A test may spawn an unlisted binary even when all its macros are understood.
    pub fn changed_unlisted_source(&self, path: &Path, listed: Option<&Path>) -> bool {
        listed.is_none()
            && path.extension().is_some_and(|ext| ext == "rs")
            && self.facts.owner(path).is_some()
            && self.changed.iter().any(|file| file == path)
    }

    /// Bounds an uncertain file of an unlisted crate by the crates that depend
    /// on it, since only those can use its library. A test can also start their
    /// binaries without depending on them, so they do not bound a changed file
    /// when one of them has a binary. Returns the reason when the dependents do
    /// not bound the file, so the whole suite is selected.
    pub fn unlisted_trigger(
        &self,
        path: &Path,
        rel: &str,
        triggers: Option<&mut BTreeMap<PathBuf, (String, Vec<PathBuf>)>>,
    ) -> Option<String> {
        const SUITE: &str = "so the configured Cargo suite is selected";
        if !self.untraced_fixture(rel, rel)
            && self
                .facts
                .compiled_only_by_tests(path, &self.view.configured_packages)
        {
            return None;
        }
        let graph = &self.facts.workspace_deps;
        let reason = if triggers.is_some() {
            self.unjudgeable(path, rel)
        } else {
            format!("`{rel}` changed")
        };
        let owner = self.facts.owner(path);
        let Some((dir, package)) = owner.and_then(|dir| graph.packages.get_key_value(dir)) else {
            return Some(format!(
                "{reason}; no configured Cargo package owns it, {SUITE}"
            ));
        };
        let reason = format!(
            "{reason}; crate `{}`, which is not in `tests.rust.packages`, owns it",
            package.name
        );
        let dependents = graph.transitive_dependents(dir);
        // An override can add a dependent that the graph has no edge for.
        let unbounded = if graph.dependency_overrides {
            Some("a dependency override can hide its dependents".to_string())
        } else if self.untraced_fixture(rel, rel) {
            Some("a test of any crate can read a fixture".to_string())
        } else if !self.changed.iter().any(|file| file == path) {
            None
        } else if package.has_binary {
            // A test starts a binary without depending on its crate.
            Some("a test can start its binary".to_string())
        } else {
            let mut users = dependents.iter().filter_map(|dep| graph.packages.get(dep));
            users.find(|user| user.has_binary).map(|user| {
                format!(
                    "a test can start the binary of `{}`, which depends on it",
                    user.name
                )
            })
        };
        if let Some(unbounded) = unbounded {
            return Some(format!("{reason}, and {unbounded}, {SUITE}"));
        }
        // Only opaque syntax needs to widen an otherwise bounded library change.
        let triggers = triggers?;
        let listed = &self.view.configured_packages;
        if dependents.iter().any(|dep| listed.contains(dep)) {
            record_pkg_trigger(triggers, dir.clone(), reason, dependents);
        }
        None
    }

    /// The tests of a package can run a file that it takes from another one.
    pub(in super::super) fn borrowed_triggers<'a>(
        &self,
        changes: impl Iterator<Item = &'a PathBuf>,
        selected: &BTreeMap<PathBuf, SelectedTest>,
        triggers: &mut BTreeMap<PathBuf, (String, Vec<PathBuf>)>,
    ) {
        let packages = &self.view.configured_packages;
        for file in changes {
            let rel = relative_path(self.root, file);
            let reached =
                |test: &SelectedTest| test.reasons.iter().any(|why| why.changed_file == rel);
            let tests = selected.iter().filter(|(_, test)| reached(test));
            let tests: Vec<_> = tests.map(|(path, _)| path).collect();
            let covered = |dir: &Path| {
                let package = std::iter::once(dir.to_path_buf()).collect();
                let own = |test: &&PathBuf| {
                    test_belongs_to_packages(self.facts, self.view, test, &package)
                };
                // A traced file with no test to run is a target that is turned off.
                self.traced.contains(&rel) && (tests.is_empty() || tests.iter().any(own))
            };
            for (dir, why) in self.facts.other_compilers(self.root, file, covered) {
                let dependents = self.facts.workspace_deps.transitive_dependents(&dir);
                if packages.is_empty() || dependents.iter().any(|dep| packages.contains(dep)) {
                    let reason = format!("`{rel}` {why}");
                    record_pkg_trigger(triggers, dir, reason, dependents);
                }
            }
        }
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
