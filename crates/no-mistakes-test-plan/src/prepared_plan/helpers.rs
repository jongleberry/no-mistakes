use super::{LockfileAnalysis, Path, PlanArgs, Result, TestFramework};
use no_mistakes_core::codebase::dependencies::graph::GraphBuildPlan;

pub(super) fn resolve_args(args: &PlanArgs) -> Result<PlanArgs> {
    if args.direct_test_owner && args.framework.is_none() {
        anyhow::bail!("--direct-test-owner requires a framework (for example, `tests plan vitest --direct-test-owner`) because direct ownership requires framework-specific test ownership");
    }
    if args.direct_test_owner && !args.entrypoints.is_empty() {
        anyhow::bail!("--direct-test-owner conflicts with --entrypoint: direct-owner selection only follows changed files and one reverse canonical graph edge; use `tests impact` for explicit entrypoint traversal");
    }
    if args.direct_test_owner
        && (args.limit_percent.is_some()
            || args.limit_files.is_some()
            || args.global_config_fallback.is_some())
    {
        anyhow::bail!("--direct-test-owner conflicts with --limit-percent, --limit-files, and --global-config-fallback; remove those policy overrides because direct ownership bypasses configured plan policy");
    }
    if args.direct_test_owner && args.unresolved_config.is_some() {
        anyhow::bail!("--direct-test-owner conflicts with --unresolved-config");
    }
    if args.direct_test_owner && args.changes.is_some() {
        anyhow::bail!("--direct-test-owner conflicts with --changes");
    }
    if args.from_git_diff.is_some() && (args.base.is_some() || args.head.is_some()) {
        anyhow::bail!("--from-git-diff conflicts with --base/--head; provide only one");
    }
    let mut args = args.clone();
    if let Some(spec) = args.from_git_diff.take() {
        let (base, head) = crate::changed_files::parse_git_diff_refspec(&spec)?;
        args.base = Some(base);
        args.head = Some(head.unwrap_or_else(|| "HEAD".to_string()));
    }
    Ok(args)
}

pub(super) fn load_changes_input(
    args: &PlanArgs,
    root: &Path,
    config: &no_mistakes_core::config::v2::NoMistakesConfig,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    collected: &mut crate::changed_files::ChangedFiles,
) -> Option<crate::plan::changes::ChangesInput> {
    let mut changes_input =
        crate::plan::changes::ChangesInput::load_from_parts(args, root, config, sources);
    if let Some(input) = &mut changes_input {
        if let Ok(report) = &input.report {
            for path in &report.changed_files {
                if let Err(error) = collected.push_manual_path(Path::new(path), root) {
                    input.report = Err(format!(
                        "Invalid changedFiles entry `{path}` in changes report: {error}"
                    ));
                    break;
                }
            }
        }
    }
    changes_input
}

pub(super) fn lockfile_packages(
    root: &Path,
    analysis: &LockfileAnalysis,
    package_manifest_analysis: &super::PackageManifestAnalysis,
) -> Vec<super::LockfileChangedPackage> {
    let mut packages = Vec::new();
    for (lockfile, diff) in &analysis.diff_by_lockfile {
        let relative = super::super::plan::relative_path(root, lockfile);
        let optional = analysis.pnpm_optional_packages.get(lockfile);
        let required = diff.all_changed_names().map(|name| (name, true));
        let probes = optional
            .into_iter()
            .flatten()
            .map(|name| (name.as_str(), false));
        for (name, warn_if_untraceable) in required.chain(probes) {
            let manifest_scope = analysis
                .pnpm_importer_paths
                .get(lockfile)
                .and_then(|paths| paths.get(name))
                .into_iter()
                .flatten()
                .map(|path| {
                    lockfile
                        .parent()
                        .unwrap_or(root)
                        .join(path)
                        .join("package.json")
                })
                .collect();
            packages.push(super::LockfileChangedPackage {
                package_name: name.to_string(),
                lockfile_rel: relative.clone(),
                manifest_scope,
                resolution_change: super::ResolutionChange::None,
                warn_if_untraceable,
            });
        }
    }
    packages.extend(package_manifest_analysis.changed_packages.iter().map(
        |(package, changed_file, manifest)| super::LockfileChangedPackage {
            package_name: package.clone(),
            lockfile_rel: changed_file.clone(),
            manifest_scope: vec![manifest.clone()],
            resolution_change: super::ResolutionChange::None,
            warn_if_untraceable: true,
        },
    ));
    packages
}

pub use no_mistakes_core::tests::plan_config::test_runner;

pub(super) fn test_framework(
    runner: no_mistakes_core::codebase::test_discovery::TestRunner,
) -> TestFramework {
    use no_mistakes_core::codebase::test_discovery::TestRunner;
    match runner {
        TestRunner::Dotnet => TestFramework::Dotnet,
        TestRunner::Playwright => TestFramework::Playwright,
        TestRunner::Vitest => TestFramework::Vitest,
        TestRunner::Swift => TestFramework::Swift,
        TestRunner::Python => TestFramework::Python,
        TestRunner::Go => TestFramework::Go,
        TestRunner::Cargo => TestFramework::Cargo,
        TestRunner::Rails => TestFramework::Rails,
        TestRunner::Php => TestFramework::Php,
        TestRunner::Java => TestFramework::Java,
        TestRunner::Kotlin => TestFramework::Kotlin,
        TestRunner::Elixir => TestFramework::Elixir,
        TestRunner::Dart => TestFramework::Dart,
        TestRunner::Bun => TestFramework::Bun,
        TestRunner::Node => TestFramework::Node,
        TestRunner::Jest => TestFramework::Jest,
    }
}

pub(super) fn framework_graph_plan(framework: TestFramework) -> GraphBuildPlan {
    if framework == TestFramework::Cargo {
        return GraphBuildPlan {
            rust_test_facts: true,
            rust_test_plan: true,
            ..GraphBuildPlan::default()
        };
    }
    let mut plan = GraphBuildPlan::test_impact();
    plan.dotnet = framework == TestFramework::Dotnet;
    // Same-namespace references need the parsed symbols even without an import.
    plan.correspondence_frontends = matches!(
        framework,
        TestFramework::Java | TestFramework::Kotlin | TestFramework::Php
    );
    plan.swift = framework == TestFramework::Swift;
    plan.vitest_mock_boundaries = framework == TestFramework::Vitest;
    let playwright = framework == TestFramework::Playwright;
    plan.playwright_routes = playwright;
    plan.playwright_selectors = playwright;
    plan.barrel_reexport_selectors = playwright;
    plan
}

pub(super) fn build_tsconfig_catalog(
    root: &Path,
    forced_tsconfig: Option<&Path>,
    tsconfig: &no_mistakes_core::codebase::ts_resolver::TsConfig,
    candidate_roots: &[std::path::PathBuf],
    root_visible_paths: &[std::path::PathBuf],
    sources: &std::sync::Arc<no_mistakes_core::codebase::ts_source::SourceStore>,
) -> std::sync::Arc<no_mistakes_core::codebase::ts_resolver::TsConfigCatalog> {
    std::sync::Arc::new(if let Some(path) = forced_tsconfig {
        let path = no_mistakes_core::config::resolve(root, path);
        no_mistakes_core::codebase::ts_resolver::TsConfigCatalog::forced(
            root,
            tsconfig.clone(),
            Some(no_mistakes_core::codebase::ts_resolver::normalize_path(
                &path,
            )),
        )
    } else {
        no_mistakes_core::codebase::ts_resolver::TsConfigCatalog::from_visible_and_sources_covering(
            root,
            candidate_roots,
            root_visible_paths,
            sources,
        )
    })
}

include!("scope_files.rs");

impl super::PreparedTestPlanRequest {
    pub(crate) fn playwright_config_projects(
        &self,
    ) -> &[no_mistakes_core::integration_tests::runner_config::PlaywrightConfigProjects] {
        &self.prepared_test_projects.playwright_config_projects
    }
}
