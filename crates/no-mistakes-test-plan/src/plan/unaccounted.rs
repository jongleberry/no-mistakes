use crate::configured_plan::cargo_docs::append_unaccounted;
use crate::configured_plan::finalize::attach_command_warnings;
use crate::configured_plan::{discover_framework_tests_from_prepared, environment, CargoPlanView};
use crate::configured_plan_candidates::selected_from_paths;
use crate::prepared_plan::PreparedTestPlanRequest;
use anyhow::Result;
use no_mistakes_core::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes_core::codebase::test_discovery::DiscoveredTests;
use no_mistakes_core::tests::{PlanArgs, TestFramework, TestPlan, TestPlanGroupResult};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

mod accounted;

pub(super) fn apply(
    args: &PlanArgs,
    prepared: &PreparedTestPlanRequest,
    plan: &mut TestPlan,
    cargo: Option<&CargoPlanView>,
) -> Result<()> {
    let enabled = match args.framework {
        Some(framework) if !args.direct_test_owner => {
            environment::configured_environment(args, framework, &prepared.config)?
                .unaccounted_changed_files_fallback
        }
        _ => false,
    };
    let mut accounted = HashSet::new();
    if let Some(view) = cargo.filter(|_| enabled) {
        let graph = prepared.graph()?;
        let facts = graph.rust_test_facts();
        if facts.failed_manifests.is_empty() {
            accounted.extend(plan.changed_files.iter().filter(|file| {
                let path = no_mistakes_core::config::resolve(&prepared.root, Path::new(file));
                facts.is_bench_only(&path)
            }));
        }
        if !view.disabled_changes.is_empty()
            && facts.unresolved_fixture_readers.is_empty()
            && facts.unjudgeable_test_macro_files.is_empty()
            && facts.failed.is_empty()
            && facts.failed_manifests.is_empty()
        {
            // An included child can run a harness whose entry path is excluded.
            let runnable = view
                .unfiltered_discovered
                .targets_by_path
                .keys()
                .filter_map(|path| facts.test_module_targets.get(path))
                .flatten()
                .map(|target| (&target.package_dir, target.target_flag, &target.target_name))
                .collect::<HashSet<_>>();
            accounted.extend(view.disabled_changes.iter().filter(|file| {
                let path = no_mistakes_core::config::resolve(&prepared.root, Path::new(file));
                only_excluded_readers(graph, &path, &view.unfiltered_discovered, &runnable)
            }));
        }
    }
    accounted::account_selections(args, prepared, plan, &mut accounted)?;
    plan.unaccounted_changed_files = plan
        .changed_files
        .iter()
        .filter(|file| !accounted.contains(*file))
        .cloned()
        .collect();

    if !enabled
        && !args.direct_test_owner
        && crate::prepared_plan::javascript_dependency_framework(args.framework)
    {
        prepared.warn_unaccounted_tsconfigs(plan);
    }
    let Some(framework) = args.framework else {
        return Ok(());
    };
    if !enabled && !args.direct_test_owner {
        super::warnings::warn_unaccounted_environment(framework, prepared, plan)?;
    }
    if !enabled || plan.unaccounted_changed_files.is_empty() {
        return Ok(());
    }

    expand_with_all_eligible(args, prepared, plan, framework, cargo)
}

fn expand_with_all_eligible(
    args: &PlanArgs,
    prepared: &PreparedTestPlanRequest,
    plan: &mut TestPlan,
    framework: TestFramework,
    cargo: Option<&CargoPlanView>,
) -> Result<()> {
    // Preserve the evidence that prompted fallback, including earlier scoped picks.
    let ordinary = std::mem::take(&mut plan.selected_tests);
    let discovered_owned;
    let (discovered, cargo_view) = match cargo {
        Some(view) => (&view.unfiltered_discovered, Some(view)),
        None => {
            discovered_owned = discover_framework_tests_from_prepared(args, framework, prepared)?;
            (&discovered_owned, None)
        }
    };
    let mut selected = ordinary
        .into_iter()
        .map(|test| (test.test_file.clone(), test))
        .collect::<BTreeMap<_, _>>();
    let mut added = Vec::new();
    let tests = selected_from_paths(&prepared.root, &discovered.tests, "unaccounted", None);
    for (path, candidate) in discovered.tests.iter().zip(tests) {
        let test = selected
            .entry(candidate.test_file.clone())
            .or_insert_with(|| {
                added.push(candidate.test_file.clone());
                candidate
            });
        if let Some(targets) = discovered.targets_by_path.get(path) {
            test.targets = targets.clone();
        }
    }
    plan.selected_tests = selected.into_values().collect();
    if let Some(view) = cargo_view {
        append_unaccounted(
            &prepared.root,
            prepared.graph()?.rust_test_facts(),
            view,
            plan,
        );
        plan.selected_tests
            .sort_by(|a, b| a.test_file.cmp(&b.test_file));
    }
    attach_command_warnings(plan, &prepared.root, discovered);
    added.sort();
    plan.groups.push(TestPlanGroupResult {
        r#type: "unaccounted".into(),
        selected: added,
        remaining: 0,
        limit: None,
        truncation: None,
    });
    plan.fallback_triggered = true;
    let reason = format!(
        "Unaccounted changed files triggered selection of all eligible tests: {}",
        args.warning_files().plain(&plan.unaccounted_changed_files)
    );
    plan.fallback_reason = Some(match plan.fallback_reason.take() {
        Some(previous) => format!("{previous}. {reason}"),
        None => reason,
    });
    Ok(())
}

// Excluded test entries can still feed scoped tests as helpers or libraries.
type RunnableTargets<'a> = HashSet<(&'a std::path::PathBuf, &'static str, &'a String)>;

fn only_excluded_readers(
    graph: &DepGraph,
    path: &Path,
    scoped: &DiscoveredTests,
    runnable: &RunnableTargets<'_>,
) -> bool {
    let facts = graph.rust_test_facts();
    graph
        .dependents_of_node(&NodeId::file(path))
        .into_iter()
        .flatten()
        .all(|(reader, _)| {
            reader.as_file().is_some_and(|file| {
                !scoped.targets_by_path.contains_key(file)
                    && graph
                        .dependents_of_node(reader)
                        .is_none_or(|n| n.is_empty())
                    && is_excluded_entry(facts, file, runnable)
            })
        })
}

fn is_excluded_entry(facts: &RustTestFacts, file: &Path, runnable: &RunnableTargets<'_>) -> bool {
    let Some(targets) = facts.test_module_targets.get(file) else {
        return false;
    };
    !targets.is_empty()
        && targets.iter().all(|target| {
            let package = facts.workspace_deps.packages.get(&target.package_dir);
            !runnable.contains(&(&target.package_dir, target.target_flag, &target.target_name))
                && target.target_flag == "--test"
                && package.is_some_and(|pkg| {
                    pkg.targets.iter().any(|entry| {
                        entry.enabled
                            && entry.flag == "--test"
                            && entry.name == target.target_name
                            && entry.entry == file
                    })
                })
        })
}
