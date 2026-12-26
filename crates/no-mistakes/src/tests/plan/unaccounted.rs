use crate::tests::configured_plan::{discover_framework_tests_from_prepared, environment};
use crate::tests::configured_plan_candidates::selected_from_paths;
use crate::tests::prepared_plan::PreparedTestPlanRequest;
use crate::tests::{PlanArgs, TestPlan, TestPlanGroupResult};
use anyhow::Result;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use no_mistakes::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes::codebase::test_discovery::DiscoveredTests;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
include!("../prepared_plan/tsconfig_warnings_tests.rs");

impl TestPlan {
    pub(crate) fn unaccounted_warning(&self) -> Option<String> {
        (!self.unaccounted_changed_files.is_empty()).then(|| {
            format!(
                "No selected test or reason accounted for these changed files: {}",
                self.unaccounted_changed_files.join(", ")
            )
        })
    }
}

pub(super) fn apply(
    args: &PlanArgs,
    prepared: &PreparedTestPlanRequest,
    plan: &mut TestPlan,
    cargo: Option<crate::tests::configured_plan::CargoPlanView>,
) -> Result<()> {
    let enabled = match args.framework {
        Some(framework) if !args.direct_test_owner => {
            environment::configured_environment(args, framework, &prepared.config)?
                .unaccounted_changed_files_fallback
        }
        _ => false,
    };
    let mut accounted = HashSet::new();
    if let Some(view) = cargo.as_ref().filter(|_| enabled) {
        let graph = prepared.graph()?;
        let facts = graph.rust_test_facts();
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
                let path = crate::config::resolve(&prepared.root, Path::new(file));
                only_excluded_readers(graph, &path, &view.unfiltered_discovered, &runnable)
            }));
        }
    }
    for test in &plan.selected_tests {
        accounted.insert(&test.test_file);
        accounted.extend(test.reasons.iter().map(|reason| &reason.changed_file));
    }
    for (alias, target) in &prepared.collected.manual_aliases {
        if accounted.contains(target) {
            accounted.insert(alias);
        }
    }
    plan.unaccounted_changed_files = plan
        .changed_files
        .iter()
        .filter(|file| !accounted.contains(*file))
        .cloned()
        .collect();

    if !enabled
        && !args.direct_test_owner
        && crate::tests::prepared_plan::javascript_dependency_framework(args.framework)
    {
        prepared.warn_unaccounted_tsconfigs(plan);
    }
    let Some(framework) = args.framework else {
        return Ok(());
    };
    if !enabled
        && !args.direct_test_owner
        && matches!(
            framework,
            crate::tests::TestFramework::Vitest | crate::tests::TestFramework::Bun
        )
    {
        for file in &plan.unaccounted_changed_files {
            if matches!(
                file.as_str(),
                ".env" | ".env.local" | ".env.test" | ".env.test.local"
            ) {
                plan.warnings.push(crate::tests::Warning {
                    r#type: "runner-environment-unaccounted".into(),
                    file: file.clone(),
                    line: None,
                    message: format!("No test accounts for `{file}`. The runner may load it before tests start. Run the affected suite or enable fallback for unaccounted changes."),
                });
            }
        }
    }
    if !enabled || plan.unaccounted_changed_files.is_empty() {
        return Ok(());
    }

    // Preserve the evidence that prompted fallback, including earlier scoped picks.
    let discovered = match cargo {
        Some(view) => view.unfiltered_discovered,
        None => discover_framework_tests_from_prepared(args, framework, prepared)?,
    };
    let mut selected = std::mem::take(&mut plan.selected_tests)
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
        plan.unaccounted_changed_files.join(", ")
    );
    plan.fallback_reason = Some(match plan.fallback_reason.take() {
        Some(previous) => format!("{previous}. {reason}"),
        None => reason,
    });
    Ok(())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
include!("unaccounted_tests.rs");

// An excluded integration-test entry is a terminal reader only when no other
// file consumes it. A helper, library or ambiguous owner can feed a scoped test
// even if the reader file itself falls outside the environment's globs.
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
