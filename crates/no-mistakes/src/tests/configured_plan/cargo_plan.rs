use super::cargo_plan_classify::{
    classify_cargo_trigger, test_belongs_to_packages, tests_or_entries_in_packages,
    CargoTriggerContext,
};
use super::cargo_plan_entries::entry_targets_for_path;
use super::cargo_plan_targets::CargoPlanView;
use crate::tests::configured_plan_candidates::selected_from_paths;
use crate::tests::plan::relative_path;
use crate::tests::SelectedTest;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use no_mistakes::codebase::dependencies::graph::DepGraph;
use no_mistakes::codebase::test_discovery::DiscoveredTests;
use no_mistakes::config::v2::schema::CargoTestRunner;
use no_mistakes::fx::PathSet;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

pub(super) struct CargoFallbackInputs<'a> {
    pub(super) root: &'a Path,
    pub(super) runner: CargoTestRunner,
    pub(super) graph: &'a DepGraph,
    pub(super) view: &'a CargoPlanView,
    pub(super) changed_files: &'a [PathBuf],
    pub(super) deleted_files: &'a [PathBuf],
    pub(super) selected_map: &'a BTreeMap<PathBuf, SelectedTest>,
    pub(super) traced_changed_files: &'a HashSet<String>,
}

pub(super) struct CargoFallbackPlan {
    pub(super) reason: String,
    pub(super) candidates: Vec<SelectedTest>,
    pub(super) affected_packages: Option<PathSet>,
}

pub(super) fn cargo_fallback_selection(
    inputs: CargoFallbackInputs<'_>,
) -> Option<CargoFallbackPlan> {
    let CargoFallbackInputs {
        root,
        runner,
        graph,
        view,
        changed_files,
        deleted_files,
        selected_map,
        traced_changed_files,
    } = inputs;
    let facts = graph.rust_test_facts();
    let traced =
        collect_traced_changed_files(root, view, selected_map, traced_changed_files, facts);
    let mut global = Vec::new();
    let mut pkg_triggers: BTreeMap<PathBuf, (String, Vec<PathBuf>)> = BTreeMap::new();

    if !facts.failed_manifests.is_empty() {
        global.push("Cargo manifest could not be parsed".to_string());
    }

    let ctx = CargoTriggerContext {
        root,
        facts,
        view,
        traced: &traced,
    };
    // An opaque include may read any input, even one with another exact reader.
    let changes = changed_files.iter().chain(deleted_files);
    let uncertain = facts
        .unresolved_fixture_readers
        .iter()
        .filter(|_| !changed_files.is_empty() || !deleted_files.is_empty());
    for path in changes.chain(uncertain) {
        let deleted = deleted_files.contains(path);
        classify_cargo_trigger(&ctx, path, deleted, &mut global, &mut pkg_triggers);
    }

    if let Some(reason) = global.first() {
        let all_fallback = tests_or_entries_in_packages(facts, view, &view.configured_packages);
        let candidates = fallback_candidates_for_tests(
            root,
            runner,
            facts,
            &all_fallback,
            &view.unfiltered_discovered,
            "cargo fallback",
            changed_files.first().or(deleted_files.first()),
        );
        return Some(CargoFallbackPlan {
            reason: reason.clone(),
            candidates,
            affected_packages: None,
        });
    }

    if pkg_triggers.is_empty() {
        return None;
    }

    let mut affected_packages = PathSet::default();
    let mut candidates = BTreeMap::new();
    let mut reasons = BTreeSet::new();
    for (pkg_dir, (reason, pkg_list)) in pkg_triggers {
        reasons.insert(reason);
        let scope_set: PathSet = pkg_list.iter().cloned().collect();
        affected_packages.extend(scope_set.iter().cloned());
        let tests = tests_or_entries_in_packages(facts, view, &scope_set);
        let fallback = fallback_candidates_for_tests(
            root,
            runner,
            facts,
            &tests,
            &view.unfiltered_discovered,
            "cargo package fallback",
            Some(&pkg_dir),
        );
        for item in fallback {
            candidates.entry(item.test_file.clone()).or_insert(item);
        }
    }

    Some(CargoFallbackPlan {
        reason: reasons.into_iter().collect::<Vec<_>>().join("; "),
        candidates: candidates.into_values().collect(),
        affected_packages: Some(affected_packages),
    })
}

pub(super) fn cargo_upgrade_fallback_targets(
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

fn collect_traced_changed_files(
    root: &Path,
    view: &CargoPlanView,
    selected_map: &BTreeMap<PathBuf, SelectedTest>,
    traced_changed_files: &HashSet<String>,
    facts: &RustTestFacts,
) -> HashSet<String> {
    let mut traced = traced_changed_files.clone();
    // A computed edge selects a candidate. Only a confirmed path to a
    // runnable test can suppress fallback for the same changed fixture.
    let possible = &facts.computed_fixture_readers;
    let resolve = |file: &String| crate::config::resolve(root, Path::new(file));
    traced.retain(|file| !possible.contains_key(&resolve(file)));
    traced.extend(view.disabled_changes.iter().cloned());
    let tests = &view.candidate_test_set;
    traced.extend(tests.iter().map(|p| relative_path(root, p)));
    let targets = &view.filtered_discovered.targets_by_path;
    for (test_path, test) in selected_map {
        for reason in &test.reasons {
            if let Some(readers) = possible.get(&resolve(&reason.changed_file)) {
                let reader = reason.path.get(1).map(resolve);
                if reader.is_none_or(|file| readers.contains(&file))
                    || targets.get(test_path).is_none_or(Vec::is_empty)
                {
                    continue;
                }
            }
            traced.insert(reason.changed_file.clone());
        }
    }
    traced
}

fn fallback_candidates_for_tests(
    root: &Path,
    runner: CargoTestRunner,
    facts: &RustTestFacts,
    tests: &[PathBuf],
    unfiltered: &DiscoveredTests,
    via: &str,
    changed_file: Option<&PathBuf>,
) -> Vec<SelectedTest> {
    let mut items = selected_from_paths(root, tests, via, changed_file);
    for item in &mut items {
        let resolved = crate::config::resolve(root, Path::new(&item.test_file));
        if let Some(targets) = unfiltered.targets_by_path.get(&resolved) {
            item.targets = targets.clone();
        } else {
            item.targets = entry_targets_for_path(root, runner, facts, &resolved);
        }
    }
    items
}
