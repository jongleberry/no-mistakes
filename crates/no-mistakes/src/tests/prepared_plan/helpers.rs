use super::{LockfileAnalysis, Path, PlanArgs, Result, TestFramework, TestRunner};
use no_mistakes::codebase::dependencies::graph::GraphBuildPlan;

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
        let (base, head) = super::super::changed_files::parse_git_diff_refspec(&spec)?;
        args.base = Some(base);
        args.head = Some(head.unwrap_or_else(|| "HEAD".to_string()));
    }
    Ok(args)
}

pub(super) fn lockfile_packages(
    root: &Path,
    analysis: &LockfileAnalysis,
) -> Vec<super::LockfileChangedPackage> {
    let mut packages: Vec<_> = analysis
        .diff_by_lockfile
        .iter()
        .flat_map(|(lockfile_path, diff)| {
            let relative = super::super::plan::relative_path(root, lockfile_path);
            diff.all_changed_names()
                .map(|name| {
                    let scopes = analysis
                        .pnpm_importer_paths
                        .get(lockfile_path)
                        .and_then(|paths| paths.get(name))
                        .into_iter()
                        .flatten()
                        .map(|path| {
                            lockfile_path
                                .parent()
                                .unwrap_or(root)
                                .join(path)
                                .join("package.json")
                        })
                        .collect();
                    super::LockfileChangedPackage {
                        package_name: name.to_string(),
                        lockfile_rel: relative.clone(),
                        manifest_scope: scopes,
                        warn_if_untraceable: true,
                    }
                })
                .collect::<Vec<_>>()
        })
        .collect();
    for (lockfile_path, optional) in &analysis.pnpm_optional_packages {
        let relative = super::super::plan::relative_path(root, lockfile_path);
        for name in optional {
            packages.push(super::LockfileChangedPackage {
                package_name: name.clone(),
                lockfile_rel: relative.clone(),
                manifest_scope: Vec::new(),
                warn_if_untraceable: false,
            });
        }
    }
    packages
}

pub(super) fn test_runner(framework: TestFramework) -> TestRunner {
    match framework {
        TestFramework::Dotnet => TestRunner::Dotnet,
        TestFramework::Playwright => TestRunner::Playwright,
        TestFramework::Vitest => TestRunner::Vitest,
        TestFramework::Swift => TestRunner::Swift,
        TestFramework::Python => TestRunner::Python,
        TestFramework::Go => TestRunner::Go,
        TestFramework::Cargo => TestRunner::Cargo,
        TestFramework::Rails => TestRunner::Rails,
        TestFramework::Php => TestRunner::Php,
        TestFramework::Java => TestRunner::Java,
        TestFramework::Kotlin => TestRunner::Kotlin,
        TestFramework::Elixir => TestRunner::Elixir,
        TestFramework::Dart => TestRunner::Dart,
        TestFramework::Jest => TestRunner::Jest,
    }
}

pub(super) fn framework_graph_plan(framework: TestFramework) -> GraphBuildPlan {
    let mut plan = GraphBuildPlan::test_impact();
    plan.dotnet = framework == TestFramework::Dotnet;
    plan.swift = framework == TestFramework::Swift;
    let playwright = framework == TestFramework::Playwright;
    plan.playwright_routes = playwright;
    plan.playwright_selectors = playwright;
    plan.barrel_reexport_selectors = playwright;
    plan
}

pub(super) fn build_tsconfig_catalog(
    root: &Path,
    forced_tsconfig: Option<&Path>,
    tsconfig: &no_mistakes::codebase::ts_resolver::TsConfig,
    candidate_roots: &[std::path::PathBuf],
    root_visible_paths: &[std::path::PathBuf],
    sources: &std::sync::Arc<no_mistakes::codebase::ts_source::SourceStore>,
) -> std::sync::Arc<no_mistakes::codebase::ts_resolver::TsConfigCatalog> {
    std::sync::Arc::new(if let Some(path) = forced_tsconfig {
        let path = crate::config::resolve(root, path);
        no_mistakes::codebase::ts_resolver::TsConfigCatalog::forced(
            root,
            tsconfig.clone(),
            Some(no_mistakes::codebase::ts_resolver::normalize_path(&path)),
        )
    } else {
        no_mistakes::codebase::ts_resolver::TsConfigCatalog::from_visible_and_sources(
            root,
            candidate_roots,
            root_visible_paths,
            sources,
        )
    })
}

pub(super) struct PlanScopeFiles {
    pub(super) discovery_files: Vec<std::path::PathBuf>,
    pub(super) skipped_files: usize,
    pub(super) resource_candidates: Vec<std::path::PathBuf>,
    pub(super) runner_graph_indexable: Vec<std::path::PathBuf>,
}

pub(super) fn discover_plan_scope_files(
    root: &Path,
    config: &no_mistakes::config::v2::NoMistakesConfig,
    visible_paths: &no_mistakes::codebase::ts_source::VisiblePathSnapshot,
    root_visible_paths: &[std::path::PathBuf],
    collected: &crate::tests::changed_files::ChangedFiles,
    excluded_configs: &std::collections::HashSet<std::path::PathBuf>,
) -> PlanScopeFiles {
    let unskipped_files = no_mistakes::codebase::ts_source::discover_files_from_visible(
        root,
        &[],
        root_visible_paths,
    );
    let discovery_files =
        no_mistakes::codebase::ts_source::filter_discovered_files_by_skip_directories(
            root,
            &config.filesystem.skip_directories,
            &unskipped_files,
        );
    let skipped_files = unskipped_files.len().saturating_sub(discovery_files.len());
    let mut resource_candidates =
        no_mistakes::codebase::ts_source::filter_paths_by_configured_skip_directories(
            root,
            &config.filesystem.skip_directories,
            visible_paths.tracked_paths_for(root).as_ref(),
        );
    // Include non-skipped deleted resources so reverse impact can follow their phantom nodes.
    resource_candidates.extend(
        collected
            .deleted
            .iter()
            .filter(|path| {
                !no_mistakes::codebase::ts_source::is_under_configured_skip_directories(
                    root,
                    path,
                    &config.filesystem.skip_directories,
                )
            })
            .cloned(),
    );
    let mut runner_graph_indexable: Vec<std::path::PathBuf> = discovery_files
        .iter()
        .filter(|path| {
            no_mistakes::codebase::dependencies::extract::is_indexable(path)
                && !excluded_configs.contains(*path)
        })
        .cloned()
        .collect();
    for path in &collected.authoritative_files {
        if no_mistakes::codebase::dependencies::extract::is_indexable(path) && path.is_file() {
            runner_graph_indexable.push(path.clone());
        }
    }
    PlanScopeFiles {
        discovery_files,
        skipped_files,
        resource_candidates,
        runner_graph_indexable,
    }
}
