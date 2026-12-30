use super::test_runner;
use crate::codebase::rules::path_filter::GlobMatcher;
use crate::codebase::test_discovery::{
    discover_tests_from_prepared_projects, PreparedTestProjects, TestRunner,
};
use crate::codebase::ts_resolver::TsConfig;
use crate::codebase::ts_source::{
    is_under_configured_skip_directories, relative_slash_path, VisiblePathSnapshot,
};
use crate::config::v2::NoMistakesConfig;
use crate::tests::configured_plan::compile_globset;
use crate::tests::configured_plan::environment::configured_environment;
use crate::tests::PlanArgs;
use anyhow::Result;
use std::path::{Path, PathBuf};

pub(super) fn collect_runner_tests(
    root: &Path,
    args: &PlanArgs,
    config: &NoMistakesConfig,
    tsconfig: &TsConfig,
    visible_paths: &VisiblePathSnapshot,
    root_visible_paths: &[PathBuf],
    prepared_test_projects: &PreparedTestProjects,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<PathBuf>> {
    let mut tests = Vec::new();
    if let Some(framework) = args.framework {
        let Ok(discovered) = discover_tests_from_prepared_projects(
            root,
            config,
            test_runner(framework),
            prepared_test_projects,
            root_visible_paths,
            tsconfig,
            Some(sources),
        ) else {
            return Ok(tests);
        };
        let (env_include, env_exclude, requested) = if args.direct_test_owner {
            (None, None, GlobMatcher::new(&[], "includeGlob")?)
        } else {
            let env = configured_environment(args, framework, config)?;
            (
                compile_globset(&env.include)?,
                compile_globset(&env.exclude)?,
                GlobMatcher::new(&args.include_glob, "includeGlob")?,
            )
        };
        for path in discovered.tests {
            if !visible_paths
                .classification_for(root, &path)
                .is_some_and(|c| c.target_is_file())
            {
                continue;
            }
            let rel = relative_slash_path(root, &path);
            if env_include.as_ref().is_none_or(|m| m.is_match(&rel))
                && env_exclude.as_ref().is_none_or(|m| !m.is_match(&rel))
                && (requested.is_empty() || requested.is_match(&rel))
            {
                tests.push(path);
            }
        }
        return Ok(tests);
    }

    // Per-runner discovery is authoritative where that runner configures
    // projects and falls back to filename matching only where it does not, so
    // a test tree outside every configured runner scope is never seeded.
    for runner in [
        TestRunner::Vitest,
        TestRunner::Playwright,
        TestRunner::Bun,
        TestRunner::Node,
        TestRunner::Jest,
        TestRunner::Cargo,
        TestRunner::Dotnet,
        TestRunner::Swift,
        TestRunner::Python,
        TestRunner::Go,
        TestRunner::Rails,
        TestRunner::Php,
        TestRunner::Java,
        TestRunner::Kotlin,
        TestRunner::Elixir,
        TestRunner::Dart,
    ] {
        if let Ok(discovered) = discover_tests_from_prepared_projects(
            root,
            config,
            runner,
            prepared_test_projects,
            root_visible_paths,
            tsconfig,
            Some(sources),
        ) {
            tests.extend(discovered.tests.into_iter().filter(|path| {
                visible_paths
                    .classification_for(root, path)
                    .is_some_and(|c| c.target_is_file())
                    && !is_under_configured_skip_directories(
                        root,
                        path,
                        &config.filesystem.skip_directories,
                    )
            }));
        }
    }
    Ok(tests)
}

pub(super) fn runner_tests(request: &super::scope::SeedScopeRequest<'_>) -> Result<Vec<PathBuf>> {
    collect_runner_tests(
        request.root,
        request.args,
        request.config,
        request.tsconfig,
        request.visible_paths,
        request.root_visible_paths,
        request.prepared_test_projects,
        request.sources,
    )
}
