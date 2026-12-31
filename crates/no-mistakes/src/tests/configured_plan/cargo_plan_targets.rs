use super::cargo_plan_entries::build_cargo_target;
use crate::codebase::rules::path_filter::GlobMatcher;
use crate::tests::configured_plan::{compile_globset, configured_environment};
use crate::tests::plan::relative_path;
use crate::tests::PlanArgs;
use crate::tests::TestFramework;
use anyhow::Result;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestModuleTarget;
use no_mistakes::codebase::dependencies::graph::DepGraph;
use no_mistakes::codebase::test_discovery::{DiscoveredTests, TestExecutionTarget};
use no_mistakes::config::v2::schema::NoMistakesConfig;
use no_mistakes::fx::PathSet;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

pub struct CargoPlanView {
    pub(super) workspace_config_fallback: bool,
    pub(super) filtered_discovered: DiscoveredTests,
    pub unfiltered_discovered: DiscoveredTests,
    pub(super) candidate_test_set: HashSet<PathBuf>,
    pub disabled_changes: BTreeSet<String>,
    pub(in crate::tests) doc_packages: PathSet,
    pub(super) configured_packages: PathSet,
    pub(super) allowed_fallback_entries: PathSet,
}

pub(in crate::tests) fn build_cargo_plan_view(
    args: &PlanArgs,
    prepared: &crate::tests::prepared_plan::PreparedTestPlanRequest,
    graph: &DepGraph,
    base: &DiscoveredTests,
    changed_files: &[PathBuf],
) -> Result<CargoPlanView> {
    #[cfg(any(test, feature = "test-support"))]
    prepared
        .cargo_view_builds
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = prepared.root.as_path();
    let config = &prepared.config;
    let env = configured_environment(args, TestFramework::Cargo, config)?;
    let include = compile_globset(&env.include)?;
    let exclude = compile_globset(&env.exclude)?;
    let requested = GlobMatcher::new(&args.include_glob, "includeGlob")?;
    let is_allowed = |path: &Path| {
        let rel = relative_path(root, path);
        include.as_ref().is_none_or(|set| set.is_match(&rel))
            && exclude.as_ref().is_none_or(|set| !set.is_match(&rel))
            && (requested.is_empty() || requested.is_match(&rel))
    };
    Ok(project(
        root,
        config,
        graph,
        base,
        changed_files,
        is_allowed,
        args.global_config_fallback
            .or(env.global_config_fallback)
            .unwrap_or(true),
    ))
}

mod impact;
mod scope;
use scope::configured_package_dirs;

fn project(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    base: &DiscoveredTests,
    changed_files: &[PathBuf],
    is_allowed: impl Fn(&Path) -> bool,
    workspace_config_fallback: bool,
) -> CargoPlanView {
    let facts = graph.rust_test_facts();
    let configured_packages = configured_package_dirs(root, config, graph);
    let mut unfiltered_discovered = base.clone();
    let mut filtered_discovered = base.clone();

    // Exclude standalone helper modules under `tests/` (`common/mod.rs`, etc.)
    // discovered by path fallback so editing them traces to tests that use them
    // instead of selecting the helper as a self-test with unresolved targets.
    let disabled: PathSet = facts
        .workspace_deps
        .packages
        .values()
        .flat_map(|package| &package.targets)
        .filter(|target| !target.enabled)
        .map(|target| target.entry.clone())
        .collect();
    // Disabled entries still explain a direct change. They must not take a
    // selection slot from runnable tests, even when declared outside the package.
    let disabled_changes = changed_files
        .iter()
        .filter(|path| disabled.contains(*path) && !facts.test_module_targets.contains_key(*path))
        .filter(|path| base.targets_by_path.get(*path).is_some_and(Vec::is_empty))
        .map(|path| relative_path(root, path))
        .collect();
    let helper_retain = |path: &PathBuf| {
        // Generic path discovery also sees excluded fixture crates. Only the
        // workspace graph can establish a runnable target under these roots.
        if path
            .strip_prefix(root)
            .is_ok_and(|rel| rel.starts_with("fixtures") || rel.starts_with("test-cases"))
        {
            return facts.test_module_targets.contains_key(path);
        }
        facts.test_module_targets.contains_key(path)
            || (!disabled.contains(path) && !facts.explicit_test_helper(path))
    };
    unfiltered_discovered.tests.retain(helper_retain);
    unfiltered_discovered
        .targets_by_path
        .retain(|path, _| helper_retain(path));
    filtered_discovered.tests.retain(helper_retain);
    filtered_discovered
        .targets_by_path
        .retain(|path, _| helper_retain(path));

    let mut allowed_fallback_entries = PathSet::default();
    for dir in &configured_packages {
        if let Some(meta) = facts.workspace_deps.packages.get(dir) {
            for target in &meta.targets {
                if target.enabled && is_allowed(&target.entry) {
                    allowed_fallback_entries.insert(target.entry.clone());
                }
            }
        }
    }
    let runner = config.tests.rust.runner;
    for (file, mod_targets) in &facts.test_module_targets {
        let scoped: Vec<&RustTestModuleTarget> = mod_targets
            .iter()
            .filter(|target| {
                configured_packages.is_empty() || configured_packages.contains(&target.package_dir)
            })
            .collect();
        if scoped.is_empty() {
            continue;
        }
        let distinct_targets: BTreeSet<(&PathBuf, &str, &str)> = scoped
            .iter()
            .map(|t| (&t.package_dir, t.target_flag, t.target_name.as_str()))
            .collect();
        if distinct_targets.len() > 1 && base.targets_by_path.get(file).is_some_and(Vec::is_empty) {
            continue;
        }
        if !is_allowed(file) {
            continue;
        }
        let unfiltered: Vec<TestExecutionTarget> = scoped
            .iter()
            .map(|target| build_cargo_target(root, runner, facts, target, false))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let filtered: Vec<TestExecutionTarget> = scoped
            .iter()
            .map(|target| build_cargo_target(root, runner, facts, target, true))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        unfiltered_discovered
            .targets_by_path
            .insert(file.clone(), unfiltered);
        filtered_discovered
            .targets_by_path
            .insert(file.clone(), filtered);
        unfiltered_discovered.tests.push(file.clone());
        filtered_discovered.tests.push(file.clone());
    }
    unfiltered_discovered.tests.sort();
    unfiltered_discovered.tests.dedup();
    filtered_discovered.tests.sort();
    filtered_discovered.tests.dedup();
    let changed_set: PathSet = changed_files.iter().cloned().collect();
    let candidate_test_set = filtered_discovered
        .tests
        .iter()
        .filter(|path| {
            !facts.harness_containers.contains(path.as_path())
                || changed_set.contains(path.as_path())
        })
        .cloned()
        .collect();

    let doc_packages = super::cargo_docs::allowed(facts, &configured_packages, is_allowed);
    CargoPlanView {
        doc_packages,
        workspace_config_fallback,
        filtered_discovered,
        unfiltered_discovered,
        candidate_test_set,
        disabled_changes,
        configured_packages,
        allowed_fallback_entries,
    }
}
