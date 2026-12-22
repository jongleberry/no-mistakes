use super::{CargoPlanView, CargoTriggerContext};
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use no_mistakes::fx::{FxHashMap, PathSet};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

impl CargoTriggerContext<'_> {
    pub(super) fn reaches_configured(&self, dir: &Path) -> bool {
        reaches_configured(self.facts, self.view, dir)
    }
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
        let mut reachable = FxHashMap::default();
        // Only synthetic triggers can be skipped. Resolve the crate before
        // applying configuration.
        self.facts
            .unresolved_fixture_readers
            .iter()
            .filter(move |file| {
                let Some(dir) = crate_owner(self.facts, file) else {
                    return false;
                };
                *reachable
                    .entry(dir.clone())
                    .or_insert_with(|| reaches_configured(self.facts, self.view, &dir))
            })
    }
}

fn reaches_configured(facts: &RustTestFacts, view: &CargoPlanView, dir: &Path) -> bool {
    let packages = &view.configured_packages;
    let graph = &facts.workspace_deps;
    graph.dependency_overrides
        || packages.is_empty()
        || packages.contains(dir)
        || !graph.packages.contains_key(dir)
        || graph
            .transitive_dependents(dir)
            .iter()
            .any(|dep| packages.contains(dep))
}

pub(in super::super) fn crate_owner(
    facts: &no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts,
    path: &Path,
) -> Option<PathBuf> {
    facts.owner(path).map(Path::to_path_buf).or_else(|| {
        path.ancestors()
            .skip(1)
            .find(|a| facts.workspace_deps.packages.contains_key(*a))
            .map(Path::to_path_buf)
    })
}

pub(in super::super) struct ChangedCargoScope {
    open: bool,
    owners: Vec<PathBuf>,
    dependent_on_changed: Option<PathSet>,
    covers_cache: FxHashMap<PathBuf, bool>,
    widened_reasons: BTreeSet<&'static str>,
}

impl ChangedCargoScope {
    pub(in super::super) fn new(
        facts: &no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts,
        view: &CargoPlanView,
        changed: &[PathBuf],
        deleted: &[PathBuf],
    ) -> Self {
        let mut scope = Self {
            open: false,
            owners: Vec::new(),
            dependent_on_changed: None,
            covers_cache: FxHashMap::default(),
            widened_reasons: BTreeSet::new(),
        };
        for path in changed.iter().chain(deleted) {
            if matches!(
                path.file_name().and_then(|name| name.to_str()),
                Some("Cargo.toml" | "Cargo.lock")
            ) {
                continue;
            }
            if path.extension().is_none_or(|ext| ext != "rs") {
                scope.open = true;
                continue;
            }
            let Some(owner) = crate_owner(facts, path) else {
                scope.open = true;
                continue;
            };
            if !facts.workspace_deps.packages.contains_key(&owner) {
                scope.open = true;
            } else if reaches_configured(facts, view, &owner) && !scope.owners.contains(&owner) {
                scope.owners.push(owner);
            }
        }
        scope
    }

    pub(in super::super) fn covers(
        &mut self,
        facts: &no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts,
        uncertain: &Path,
    ) -> bool {
        let Some(owner) = crate_owner(facts, uncertain) else {
            return true;
        };
        if !facts.workspace_deps.packages.contains_key(&owner) {
            return true;
        }
        if let Some(covers) = self.covers_cache.get(&owner) {
            return *covers;
        }
        if self.dependent_on_changed.is_none() {
            let dependent_on_changed = self
                .owners
                .iter()
                .flat_map(|changed| facts.workspace_deps.transitive_dependents(changed))
                .collect();
            self.dependent_on_changed = Some(dependent_on_changed);
        }
        let uncertain_depends_on_changed = self
            .dependent_on_changed
            .as_ref()
            .is_some_and(|dependents| dependents.contains(&owner));
        let dependents = facts.workspace_deps.transitive_dependents(&owner);
        let changed_depends_on_uncertain = self
            .owners
            .iter()
            .any(|changed| dependents.iter().any(|dep| dep == changed));
        let reachable = uncertain_depends_on_changed || changed_depends_on_uncertain;
        let covers = if reachable {
            true
        } else if self.open {
            self.widened_reasons.insert(
                "wider selection was retained because a changed file was not an owned Rust source",
            );
            true
        } else if facts.workspace_deps.dependency_overrides {
            self.widened_reasons.insert(
                "wider selection was retained because Cargo dependency overrides make crate reachability uncertain",
            );
            true
        } else {
            false
        };
        self.covers_cache.insert(owner, covers);
        covers
    }

    pub(in super::super) fn widened_reasons(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.widened_reasons.iter().copied()
    }
}
