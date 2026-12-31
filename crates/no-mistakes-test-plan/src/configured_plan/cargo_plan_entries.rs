use crate::configured_plan_candidates::selected_from_paths;
use no_mistakes_core::codebase::dependencies::graph::rust_test_facts::{
    RustTestFacts, RustTestModuleTarget,
};
use no_mistakes_core::codebase::test_discovery::{
    cargo_base_command, DiscoveredTests, TestExecutionTarget,
};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::schema::CargoTestRunner;
use no_mistakes_core::tests::targets_commands::fits_cargo_command;
use no_mistakes_core::tests::SelectedTest;
use std::path::{Path, PathBuf};

pub struct CargoTargetSpec<'a> {
    pub(super) pkg_dir: &'a Path,
    pub(super) pkg_name: &'a str,
    pub(super) manifest_path: &'a Path,
    pub(super) flag: Option<&'static str>,
    pub(super) target_name: &'a str,
    pub(super) features: &'a [String],
    pub(super) exact_tests: &'a [String],
    pub(super) module_path: Option<&'a str>,
}

pub fn build_cargo_target_entry(
    root: &Path,
    runner: CargoTestRunner,
    spec: CargoTargetSpec<'_>,
) -> TestExecutionTarget {
    let manifest = relative_slash_path(root, spec.manifest_path);
    let scope = relative_slash_path(root, spec.pkg_dir);
    let config = if scope.is_empty() { ".".into() } else { scope };
    let mut runner_args = vec![
        "--manifest-path".into(),
        manifest,
        "-p".into(),
        spec.pkg_name.to_string(),
    ];
    if !spec.features.is_empty() {
        runner_args.extend(["--features".into(), spec.features.join(",")]);
    }
    if let Some(flag) = spec.flag {
        runner_args.push(flag.into());
        if !matches!(flag, "--lib" | "--doc") {
            runner_args.push(spec.target_name.to_string());
        }
    }
    let base_command = cargo_base_command(runner);
    if let Some(mod_path) = spec.module_path {
        match runner {
            CargoTestRunner::Nextest => {
                runner_args.extend(["-E".into(), format!("test(/^{mod_path}::/)")]);
            }
            CargoTestRunner::CargoTest => {
                runner_args.push("--".into());
                let filter_start = runner_args.len();
                if !spec.exact_tests.is_empty() {
                    runner_args.push("--exact".into());
                    runner_args.extend_from_slice(spec.exact_tests);
                    if !fits_cargo_command(&base_command, &runner_args) {
                        runner_args.truncate(filter_start);
                    }
                }
                if runner_args.len() == filter_start {
                    runner_args.push(format!("{mod_path}::"));
                }
            }
        }
    }
    TestExecutionTarget {
        cwd: None,
        runner: "cargo".into(),
        config: Some(config),
        workspace: false,
        project: Some(spec.pkg_name.to_string()),
        base_command,
        runner_args,
    }
}

pub fn build_cargo_target(
    root: &Path,
    runner: CargoTestRunner,
    facts: &RustTestFacts,
    target: &RustTestModuleTarget,
    with_filter: bool,
) -> TestExecutionTarget {
    let package_only = facts
        .workspace_deps
        .packages
        .get(&target.package_dir)
        .is_some_and(|meta| {
            meta.conditional
                .contains(target.target_flag, &target.target_name)
        });
    build_cargo_target_entry(
        root,
        runner,
        CargoTargetSpec {
            pkg_dir: &target.package_dir,
            pkg_name: &target.package_name,
            manifest_path: &target.manifest_path,
            flag: (!package_only).then_some(target.target_flag),
            target_name: &target.target_name,
            features: &target.features,
            exact_tests: &target.exact_tests,
            module_path: (with_filter && !package_only)
                .then_some(target.module_path.as_deref())
                .flatten()
                .filter(|_| !target.unjudgeable_macro),
        },
    )
}

pub fn entry_targets_for_path(
    root: &Path,
    runner: CargoTestRunner,
    facts: &RustTestFacts,
    path: &Path,
) -> Vec<TestExecutionTarget> {
    let mut out = Vec::new();
    for (dir, meta) in &facts.workspace_deps.packages {
        for target in &meta.targets {
            if target.enabled && target.entry == path {
                out.push(build_cargo_target_entry(
                    root,
                    runner,
                    CargoTargetSpec {
                        pkg_dir: dir,
                        pkg_name: &meta.name,
                        manifest_path: &meta.manifest_path,
                        flag: (!meta.conditional.contains(target.flag, &target.name))
                            .then_some(target.flag),
                        target_name: &target.name,
                        features: meta.features.required(target.flag, &target.name),
                        exact_tests: &[],
                        module_path: None,
                    },
                ));
            }
        }
    }
    out
}

pub fn fallback_candidates_for_tests(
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
        let resolved = no_mistakes_core::config::resolve(root, Path::new(&item.test_file));
        if let Some(targets) = unfiltered.targets_by_path.get(&resolved) {
            item.targets = targets.clone();
        } else {
            item.targets = entry_targets_for_path(root, runner, facts, &resolved);
        }
    }
    items
}
