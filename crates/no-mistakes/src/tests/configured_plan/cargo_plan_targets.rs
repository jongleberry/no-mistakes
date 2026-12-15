use crate::codebase::rules::path_filter::GlobMatcher;
use crate::tests::configured_plan::{compile_globset, configured_environment};
use crate::tests::plan::relative_path;
use crate::tests::PlanArgs;
use crate::tests::TestFramework;
use anyhow::Result;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestModuleTarget;
use no_mistakes::codebase::dependencies::graph::DepGraph;
use no_mistakes::codebase::test_discovery::{
    cargo_base_command, DiscoveredTests, TestExecutionTarget,
};
use no_mistakes::codebase::ts_resolver::normalize_path;
use no_mistakes::config::v2::schema::{CargoTestRunner, NoMistakesConfig};
use no_mistakes::fx::PathSet;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

pub(super) struct CargoPlanView {
    pub(super) filtered_discovered: DiscoveredTests,
    pub(super) unfiltered_discovered: DiscoveredTests,
    pub(super) candidate_test_set: HashSet<PathBuf>,
    pub(super) configured_packages: PathSet,
}

pub(super) fn build_cargo_plan_view(
    args: &PlanArgs,
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    base: &DiscoveredTests,
    changed_files: &[PathBuf],
) -> Result<CargoPlanView> {
    let facts = graph.rust_test_facts();
    let configured_packages = configured_package_dirs(root, config, graph);
    let env = configured_environment(args, TestFramework::Cargo, config)?;
    let include = compile_globset(&env.include)?;
    let exclude = compile_globset(&env.exclude)?;
    let requested = GlobMatcher::new(&args.include_glob, "includeGlob")?;
    let mut unfiltered_discovered = base.clone();
    let mut filtered_discovered = base.clone();

    // Exclude standalone helper modules under `tests/` (`common/mod.rs`, etc.)
    // discovered by path fallback so editing them traces to tests that use them
    // instead of selecting the helper as a self-test with unresolved targets.
    let helper_retain = |path: &PathBuf| {
        facts.test_module_targets.contains_key(path) || !facts.explicit_test_helper(path)
    };
    unfiltered_discovered.tests.retain(helper_retain);
    unfiltered_discovered
        .targets_by_path
        .retain(|path, _| helper_retain(path));
    filtered_discovered.tests.retain(helper_retain);
    filtered_discovered
        .targets_by_path
        .retain(|path, _| helper_retain(path));

    let runner = config.tests.rust.runner;
    for (file, mod_targets) in &facts.test_module_targets {
        let scoped: Vec<&RustTestModuleTarget> = mod_targets
            .iter()
            .filter(|target| {
                configured_packages.is_empty()
                    || configured_packages.contains(&target.package_dir)
            })
            .collect();
        if scoped.is_empty() {
            continue;
        }
        if scoped.len() > 1
            && base
                .targets_by_path
                .get(file)
                .is_some_and(Vec::is_empty)
        {
            continue;
        }
        let rel = relative_path(root, file);
        let allowed = include.as_ref().is_none_or(|set| set.is_match(&rel))
            && exclude.as_ref().is_none_or(|set| !set.is_match(&rel))
            && (requested.is_empty() || requested.is_match(&rel));
        if !allowed {
            continue;
        }
        let unfiltered: Vec<TestExecutionTarget> = scoped
            .iter()
            .map(|target| build_cargo_target(root, runner, target, false))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let filtered: Vec<TestExecutionTarget> = scoped
            .iter()
            .map(|target| build_cargo_target(root, runner, target, true))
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

    Ok(CargoPlanView {
        filtered_discovered,
        unfiltered_discovered,
        candidate_test_set,
        configured_packages,
    })
}

fn configured_package_dirs(root: &Path, config: &NoMistakesConfig, graph: &DepGraph) -> PathSet {
    if config.tests.rust.packages.is_empty() {
        return graph
            .rust_test_facts()
            .workspace_deps
            .packages
            .keys()
            .cloned()
            .collect();
    }
    config
        .tests
        .rust
        .packages
        .iter()
        .map(|dir| normalize_path(&crate::config::resolve(root, Path::new(dir))))
        .collect()
}

fn build_cargo_target(
    root: &Path,
    runner: CargoTestRunner,
    target: &RustTestModuleTarget,
    with_filter: bool,
) -> TestExecutionTarget {
    let manifest =
        no_mistakes::codebase::ts_source::relative_slash_path(root, &target.manifest_path);
    let scope = no_mistakes::codebase::ts_source::relative_slash_path(root, &target.package_dir);
    let config = if scope.is_empty() {
        ".".to_string()
    } else {
        scope
    };
    let mut runner_args = vec![
        "--manifest-path".into(),
        manifest,
        "-p".into(),
        target.package_name.clone(),
        target.target_flag.into(),
    ];
    if target.target_flag != "--lib" {
        runner_args.push(target.target_name.clone());
    }
    if with_filter && !target.unjudgeable_macro {
        if let Some(mod_path) = &target.module_path {
            match runner {
                CargoTestRunner::Nextest => {
                    runner_args.push("-E".into());
                    runner_args.push(format!("test(/^{mod_path}::/)"));
                }
                CargoTestRunner::CargoTest => {
                    runner_args.push("--".into());
                    runner_args.push(format!("{mod_path}::"));
                }
            }
        }
    }
    TestExecutionTarget {
        runner: "cargo".into(),
        config: Some(config),
        workspace: false,
        project: Some(target.package_name.clone()),
        base_command: cargo_base_command(runner),
        runner_args,
    }
}
