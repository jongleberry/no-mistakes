use super::super::{cargo_fallback_selection, cargo_upgrade_fallback_targets, CargoFallbackInputs};
use super::{project, CargoPlanView, NoMistakesConfig, Path, PathBuf, TestFramework};
use crate::impact_graph::ImpactGraph;
use no_mistakes_core::config::v2::schema::TestPlanGroupType;
use no_mistakes_core::tests::configured_plan_candidates::{
    group_candidates, merge_selected, CandidateContext, CoverageHints,
};
use no_mistakes_core::tests::{SelectedTest, Warning, WarningKey};
use std::collections::{BTreeMap, HashMap, HashSet};

impl CargoPlanView {
    /// Impact has no plan environment, group budget or user include filter.
    /// Use the same Cargo ownership and uncertainty decisions on the prepared graph.
    pub fn add_impact(
        root: &Path,
        config: &NoMistakesConfig,
        impact: &ImpactGraph,
        (whole_files, uncertain_files): (&[PathBuf], &[PathBuf]),
        selected: &mut HashMap<PathBuf, SelectedTest>,
        (warnings, seen): (&mut Vec<Warning>, &mut HashSet<WarningKey>),
    ) -> Option<String> {
        let base = impact.cargo_discovered.as_ref()?;
        let graph = &impact.graph;
        // An unrelated JS entrypoint must not trigger a fallback because a
        // build script in the same repository is opaque.
        let (mut changed, deleted): (Vec<_>, Vec<_>) = whole_files
            .iter()
            .filter(|file| cargo_input(root, graph, file))
            .cloned()
            .partition(|file| impact.visible_files.contains(file));
        if changed.is_empty() && deleted.is_empty() && uncertain_files.is_empty() {
            return None;
        }
        let (changed_files, deleted_files) = (changed.as_slice(), deleted.as_slice());
        let view = project(root, config, graph, base, changed_files, |_| true, true);
        let context = CandidateContext {
            dotnet: None,
            reason_limit: usize::MAX,
            root,
            changed_files,
            graph,
            all_tests: &view.filtered_discovered.tests,
            support: &view.filtered_discovered.support,
            all_test_set: &view.candidate_test_set,
            test_filter: &impact.test_filter,
            used: &HashSet::new(),
            hints: &CoverageHints::default(),
        };
        let mut picks = BTreeMap::<PathBuf, SelectedTest>::new();
        for group in [TestPlanGroupType::Direct, TestPlanGroupType::Dependencies] {
            for mut test in group_candidates(group, TestFramework::Cargo, context, warnings, seen) {
                let file = no_mistakes_core::config::resolve(root, Path::new(&test.test_file));
                if let Some(targets) = view.filtered_discovered.targets_by_path.get(&file) {
                    test.targets.clone_from(targets);
                }
                picks
                    .entry(file)
                    .and_modify(|old| merge_selected(old, &test))
                    .or_insert(test);
            }
        }
        changed.extend_from_slice(uncertain_files);
        let cargo = cargo_fallback_selection(CargoFallbackInputs {
            root,
            runner: config.tests.rust.runner,
            graph,
            view: &view,
            changed_files: &changed,
            deleted_files,
            selected_map: &mut picks,
            // Both groups are already present and neither has a limit.
            dependencies: Vec::new(),
            links: None,
        });
        for warning in cargo.warnings {
            if seen.insert(no_mistakes_core::tests::warning_key(&warning)) {
                warnings.push(warning);
            }
        }
        let fallback = cargo.plan;
        if let Some(fallback) = &fallback {
            cargo_upgrade_fallback_targets(
                root,
                graph.rust_test_facts(),
                &view,
                fallback.affected_packages.as_ref(),
                &mut picks,
            );
            for test in &fallback.candidates {
                no_mistakes_core::tests::plan::merge_selected_by_test_file(root, selected, test);
            }
        }
        // A tests/ helper matched by filename is not itself a runnable target.
        for path in &base.tests {
            if graph.rust_test_facts().explicit_test_helper(path)
                && !view.filtered_discovered.targets_by_path.contains_key(path)
                && !impact.test_filter.is_native_member(root, path)
            {
                selected.remove(path);
            }
        }
        for test in picks.values() {
            no_mistakes_core::tests::plan::merge_selected_by_test_file(root, selected, test);
        }
        fallback.map(|fallback| fallback.reason)
    }
}

fn cargo_input(root: &Path, graph: &super::DepGraph, path: &Path) -> bool {
    use no_mistakes_core::codebase::dependencies::graph::NodeId;
    path.extension().is_some_and(|ext| ext == "rs")
        || matches!(
            path.file_name().and_then(|name| name.to_str()),
            Some("Cargo.toml" | "Cargo.lock")
        )
        || (!no_mistakes_core::codebase::dependencies::extract::is_indexable(path)
            && (!graph
                .rust_test_facts()
                .unresolved_fixture_readers
                .is_empty()
                || path.strip_prefix(root).is_ok_and(|rel| {
                    rel.iter()
                        .any(|part| part == "fixtures" || part == "test-cases")
                })))
        || graph
            .dependents_of_node(&NodeId::file(path))
            .is_some_and(|edges| {
                edges.iter().any(|(node, _)| {
                    node.as_file()
                        .is_some_and(|file| file.extension().is_some_and(|ext| ext == "rs"))
                })
            })
}
