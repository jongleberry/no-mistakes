use super::cargo_plan_classify::{
    classify_cargo_trigger, tests_or_entries_in_packages, CargoTriggerContext,
};
use super::cargo_plan_entries::fallback_candidates_for_tests;
use super::cargo_plan_targets::{gates, CargoPlanView};
use super::native_fallback::untraced_deleted_file_warning;
mod binaries;
pub mod deleted;
mod traces;
mod upgrade;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::config::v2::schema::CargoTestRunner;
use no_mistakes_core::fx::PathSet;
use no_mistakes_core::tests::{SelectedTest, TestFramework, Warning};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use traces::collect_traced_changed_files;
pub use upgrade::cargo_upgrade_fallback_targets;

pub struct CargoFallbackInputs<'a> {
    pub root: &'a Path,
    pub runner: CargoTestRunner,
    pub graph: &'a DepGraph,
    pub view: &'a CargoPlanView,
    pub changed_files: &'a [PathBuf],
    pub deleted_files: &'a [PathBuf],
    pub selected_map: &'a mut BTreeMap<PathBuf, SelectedTest>,
    pub dependencies: Vec<SelectedTest>,
    pub links: Option<&'a no_mistakes_core::codebase::dependencies::graph::LinkedInputs>,
}

pub struct CargoFallbackPlan {
    pub reason: String,
    pub candidates: Vec<SelectedTest>,
    pub affected_packages: Option<PathSet>,
}

pub struct CargoFallbackResult {
    pub plan: Option<CargoFallbackPlan>,
    pub warnings: Vec<Warning>,
}

pub fn cargo_fallback_selection(inputs: CargoFallbackInputs<'_>) -> CargoFallbackResult {
    let CargoFallbackInputs {
        root,
        runner,
        graph,
        view,
        changed_files,
        deleted_files,
        selected_map,
        dependencies,
        links,
    } = inputs;
    let facts = graph.rust_test_facts();
    let traced = collect_traced_changed_files(
        root,
        view,
        selected_map,
        dependencies,
        (facts, graph),
        changed_files.iter().chain(deleted_files),
    );
    let mut global = Vec::new();
    let mut pkg_triggers: BTreeMap<PathBuf, (String, Vec<PathBuf>)> = BTreeMap::new();
    if !facts.failed_manifests.is_empty() {
        global.push("Cargo manifest could not be parsed".to_string());
    }

    let ctx = CargoTriggerContext {
        root,
        facts,
        graph,
        view,
        traced: &traced.files,
        binary: &traced.binary,
        unit_only: &traced.unit_only,
        changed: changed_files,
        links,
    };
    let has_non_bench_change = changed_files
        .iter()
        .chain(deleted_files)
        .any(|p| !facts.is_bench_only(p));
    // Every opaque reader is independent of exact traces in other tests.
    let changes = changed_files.iter().chain(deleted_files);
    let mut uncertain = BTreeSet::new();
    if has_non_bench_change {
        uncertain.extend(ctx.uncertain_readers());
        uncertain.extend(
            facts
                .failed
                .iter()
                .filter(|path| facts.failed_test_target_or_helper(path)),
        );
    }
    let mut warnings = Vec::new();
    for path in changes.chain(uncertain) {
        let deleted = deleted_files.contains(path);
        let mut triggered =
            classify_cargo_trigger(&ctx, path, path, deleted, &mut global, &mut pkg_triggers);
        if let Some(inputs) = ctx.links {
            for alias in inputs.directory_aliases(path) {
                triggered |= classify_cargo_trigger(
                    &ctx,
                    &alias,
                    path,
                    deleted,
                    &mut global,
                    &mut pkg_triggers,
                );
            }
        }
        if triggered && deleted {
            warnings.push(untraced_deleted_file_warning(
                TestFramework::Cargo,
                root,
                path,
            ));
        }
    }
    if has_non_bench_change {
        ctx.shared_triggers(&mut pkg_triggers);
    }
    let changes = changed_files.iter().chain(deleted_files);
    ctx.borrowed_triggers(changes, selected_map, &mut pkg_triggers);
    if global.is_empty() {
        let files = changed_files.iter().chain(deleted_files);
        gates::append_bench_skipped_warnings(root, facts, files, selected_map, &mut warnings);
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
        return CargoFallbackResult {
            plan: Some(CargoFallbackPlan {
                reason: reason.clone(),
                candidates,
                affected_packages: None,
            }),
            warnings,
        };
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

    for pick in binaries::picks(root, facts, view, &traced.other_binaries) {
        reasons.insert(pick.reason);
        affected_packages.extend(pick.packages.iter().cloned());
        let added = fallback_candidates_for_tests(
            root,
            runner,
            facts,
            &pick.tests,
            &view.unfiltered_discovered,
            "cargo binary integration test",
            Some(pick.changed),
        );
        for item in added {
            candidates.entry(item.test_file.clone()).or_insert(item);
        }
    }

    CargoFallbackResult {
        plan: (!reasons.is_empty()).then(|| CargoFallbackPlan {
            reason: reasons.into_iter().collect::<Vec<_>>().join("; "),
            candidates: candidates.into_values().collect(),
            affected_packages: Some(affected_packages),
        }),
        warnings,
    }
}
