use super::test_runner;
use anyhow::Result;
use no_mistakes_core::codebase::rules::path_filter::GlobMatcher;
use no_mistakes_core::codebase::test_discovery::{
    discover_tests_from_prepared_projects, TestRunner,
};
use no_mistakes_core::codebase::ts_source::{
    is_under_configured_skip_directories, relative_slash_path,
};
use no_mistakes_core::tests::plan_config::{compile_globset, configured_environment};
use std::path::PathBuf;

pub(super) fn collect_runner_tests(
    request: &super::scope::SeedScopeRequest<'_>,
) -> Result<Vec<PathBuf>> {
    let super::scope::SeedScopeRequest {
        root,
        args,
        config,
        tsconfig,
        visible_paths,
        root_visible_paths,
        prepared_test_projects,
        sources,
        ..
    } = *request;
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
    collect_runner_tests(request)
}

/// Seed the same import closure as setup modules in project-scoped plans.
pub(super) fn jest_transform_inputs(request: &super::scope::SeedScopeRequest<'_>) -> Vec<PathBuf> {
    if request
        .args
        .framework
        .is_some_and(|f| test_runner(f) != TestRunner::Jest)
    {
        return Vec::new();
    }
    request
        .prepared_test_projects
        .prepared_projects(TestRunner::Jest)
        .into_iter()
        .flatten()
        .filter_map(|p| p.jest.as_ref())
        .flat_map(|j| j.transform_inputs.values().flat_map(|inputs| &inputs.files))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|p| request.root.join(p))
        .collect()
}

impl super::PreparedTestPlanRequest {
    #[doc(hidden)]
    pub fn previous_babel_key(&self, path: &std::path::Path) -> bool {
        let has_key = |s: &str| {
            serde_json::from_str::<serde_json::Value>(s).is_ok_and(|v| v.get("babel").is_some())
        };
        if let Some(before) = self.revisions.read_base(path) {
            return has_key(&before);
        }
        if let Some(diff) = self
            .collected
            .diff_files
            .iter()
            .find(|diff| diff.path == path)
        {
            if diff.status == no_mistakes_core::tests::diff_parser::DiffFileStatus::Deleted {
                return has_key(&diff.removed_lines.join("\n"));
            }
            if let Ok((before, _)) = no_mistakes_core::tests::json_assets::diff::endpoints(
                &self.args,
                &self.collected,
                &self.sources,
                &self.revisions,
                path,
            ) {
                return has_key(&before);
            }
        }
        self.revisions
            .read_git_diff_head(path)
            .as_deref()
            .is_some_and(has_key)
    }
}
