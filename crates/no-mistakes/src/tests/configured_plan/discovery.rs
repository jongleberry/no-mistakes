use super::{configured_environment, PlanArgs, TestFramework};
use crate::codebase::rules::path_filter::GlobMatcher;
use crate::codebase::testing_analysis::discovered_tests::DiscoveryScope;
use crate::tests::plan::relative_path;
use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};
use no_mistakes::codebase::test_discovery::DiscoveredTests;
use no_mistakes_rule_kernel::paths::without_dot_slash;
use std::collections::HashSet;
use std::path::PathBuf;

pub fn discover_framework_tests_from_prepared(
    args: &PlanArgs,
    framework: TestFramework,
    prepared: &super::super::prepared_plan::PreparedTestPlanRequest,
) -> Result<DiscoveredTests> {
    let discovered = prepared.discover_tests(framework)?;
    scope_framework_tests(args, framework, prepared, discovered)
}

#[doc(hidden)]
pub fn discover_framework_tests_for_runner_presence(
    args: &PlanArgs,
    framework: TestFramework,
    prepared: &super::super::prepared_plan::PreparedTestPlanRequest,
) -> Result<DiscoveredTests> {
    let discovered = prepared.discover_tests_including_unprepared(framework)?;
    scope_framework_tests(args, framework, prepared, discovered)
}

fn scope_framework_tests(
    args: &PlanArgs,
    framework: TestFramework,
    prepared: &super::super::prepared_plan::PreparedTestPlanRequest,
    mut discovered: DiscoveredTests,
) -> Result<DiscoveredTests> {
    let env = configured_environment(args, framework, &prepared.config)?;
    let scope = DiscoveryScope {
        include: compile_globset(&env.include)?,
        exclude: compile_globset(&env.exclude)?,
        requested: GlobMatcher::new(&args.include_glob, "includeGlob")?,
    };
    // `support` stays whole: it says that a changed file is a helper, and one
    // outside the scope can still serve tests inside it.
    discovered
        .tests
        .retain(|path| scope.allows(&relative_path(&prepared.root, path)));
    discovered.scope = Some(std::sync::Arc::new(scope));
    let allowed: HashSet<PathBuf> = discovered.tests.iter().cloned().collect();
    discovered
        .targets_by_path
        .retain(|path, _| allowed.contains(path));
    Ok(discovered)
}

pub fn compile_globset(patterns: &[String]) -> Result<Option<GlobSet>> {
    if patterns.is_empty() {
        return Ok(None);
    }
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        builder.add(Glob::new(without_dot_slash(pattern))?);
    }
    Ok(Some(builder.build()?))
}
