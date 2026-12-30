use super::super::cargo_plan_classify::test_belongs_to_packages;
use super::super::cargo_plan_targets::CargoPlanView;
use crate::tests::SelectedTest;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use no_mistakes::fx::PathSet;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(in crate::tests::configured_plan) fn cargo_upgrade_fallback_targets(
    root: &Path,
    facts: &RustTestFacts,
    view: &CargoPlanView,
    affected_packages: Option<&PathSet>,
    selected_map: &mut BTreeMap<PathBuf, SelectedTest>,
) {
    for (path, test) in selected_map.iter_mut() {
        let in_scope = match affected_packages {
            None => true,
            Some(pkgs) => test_belongs_to_packages(facts, view, path, pkgs),
        };
        if !in_scope {
            continue;
        }
        let resolved = crate::config::resolve(root, Path::new(&test.test_file));
        if let Some(targets) = view.unfiltered_discovered.targets_by_path.get(&resolved) {
            test.targets = targets.clone();
        }
    }
}
