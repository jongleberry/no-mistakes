use super::{owner_pkg_dir, CargoPlanView};
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use no_mistakes::fx::{fx_set, PathSet};
use std::path::{Path, PathBuf};

pub(crate) fn test_belongs_to_packages(
    facts: &RustTestFacts,
    view: &CargoPlanView,
    path: &Path,
    packages: &PathSet,
) -> bool {
    owner_pkg_dir(facts, view, path).is_some_and(|dir| packages.contains(&dir))
        || facts
            .test_module_targets
            .get(path)
            .is_some_and(|targets| targets.iter().any(|t| packages.contains(&t.package_dir)))
}

pub(crate) fn tests_or_entries_in_packages(
    facts: &RustTestFacts,
    view: &CargoPlanView,
    packages: &PathSet,
) -> Vec<PathBuf> {
    let mut seen = fx_set();
    let mut out = Vec::new();
    for path in &view.unfiltered_discovered.tests {
        if test_belongs_to_packages(facts, view, path, packages) && seen.insert(path.clone()) {
            out.push(path.clone());
        }
    }
    for dir in packages {
        if out.iter().any(|p| {
            owner_pkg_dir(facts, view, p).as_ref() == Some(dir)
                || facts
                    .test_module_targets
                    .get(p)
                    .is_some_and(|targets| targets.iter().any(|t| &t.package_dir == dir))
        }) {
            continue;
        }
        if let Some(meta) = facts.workspace_deps.packages.get(dir) {
            for target in &meta.targets {
                if target.enabled
                    && view.allowed_fallback_entries.contains(&target.entry)
                    && seen.insert(target.entry.clone())
                {
                    out.push(target.entry.clone());
                }
            }
        }
    }
    out
}
