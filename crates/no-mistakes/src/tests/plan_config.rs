use super::{PlanArgs, TestFramework};
use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};
use no_mistakes::codebase::test_discovery::TestRunner;
use no_mistakes::config::v2::schema::{
    NoMistakesConfig, TestPlanEnvironment, TestPlanFrameworkConfig, TestPlanGroup,
    TestPlanGroupType, TestPlanIgnoredChangedTestsFramework,
};
use no_mistakes_rule_kernel::paths::without_dot_slash;

pub const UNTRACED_DELETED_FILE_WARNING: &str = "untraced-deleted-file";

pub fn framework_name(framework: TestFramework) -> &'static str {
    match framework {
        TestFramework::Playwright => "playwright",
        TestFramework::Vitest => "vitest",
        TestFramework::Dotnet => "dotnet",
        TestFramework::Swift => "swift",
        TestFramework::Python => "python",
        TestFramework::Go => "go",
        TestFramework::Cargo => "cargo",
        TestFramework::Rails => "rails",
        TestFramework::Php => "php",
        TestFramework::Java => "java",
        TestFramework::Kotlin => "kotlin",
        TestFramework::Elixir => "elixir",
        TestFramework::Dart => "dart",
        TestFramework::Bun => "bun",
        TestFramework::Node => "node",
        TestFramework::Jest => "jest",
    }
}

pub fn framework_plan(
    config: &NoMistakesConfig,
    framework: TestFramework,
) -> &TestPlanFrameworkConfig {
    match framework {
        TestFramework::Dotnet => &config.test_plan.dotnet,
        TestFramework::Playwright => &config.test_plan.playwright,
        TestFramework::Vitest => &config.test_plan.vitest,
        TestFramework::Swift => &config.test_plan.swift,
        TestFramework::Python => &config.test_plan.python,
        TestFramework::Go => &config.test_plan.go,
        TestFramework::Cargo => &config.test_plan.cargo,
        TestFramework::Rails => &config.test_plan.rails,
        TestFramework::Php => &config.test_plan.php,
        TestFramework::Java => &config.test_plan.java,
        TestFramework::Kotlin => &config.test_plan.kotlin,
        TestFramework::Elixir => &config.test_plan.elixir,
        TestFramework::Dart => &config.test_plan.dart,
        TestFramework::Bun => &config.test_plan.bun,
        TestFramework::Node => &config.test_plan.node,
        TestFramework::Jest => &config.test_plan.jest,
    }
}

pub fn test_runner(framework: TestFramework) -> TestRunner {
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
        TestFramework::Bun => TestRunner::Bun,
        TestFramework::Node => TestRunner::Node,
        TestFramework::Jest => TestRunner::Jest,
    }
}

pub fn ignored_runner(framework: TestPlanIgnoredChangedTestsFramework) -> TestRunner {
    match framework {
        TestPlanIgnoredChangedTestsFramework::Dotnet => TestRunner::Dotnet,
        TestPlanIgnoredChangedTestsFramework::Playwright => TestRunner::Playwright,
        TestPlanIgnoredChangedTestsFramework::Vitest => TestRunner::Vitest,
        TestPlanIgnoredChangedTestsFramework::Swift => TestRunner::Swift,
        TestPlanIgnoredChangedTestsFramework::Python => TestRunner::Python,
        TestPlanIgnoredChangedTestsFramework::Go => TestRunner::Go,
        TestPlanIgnoredChangedTestsFramework::Cargo => TestRunner::Cargo,
        TestPlanIgnoredChangedTestsFramework::Rails => TestRunner::Rails,
        TestPlanIgnoredChangedTestsFramework::Php => TestRunner::Php,
        TestPlanIgnoredChangedTestsFramework::Java => TestRunner::Java,
        TestPlanIgnoredChangedTestsFramework::Kotlin => TestRunner::Kotlin,
        TestPlanIgnoredChangedTestsFramework::Elixir => TestRunner::Elixir,
        TestPlanIgnoredChangedTestsFramework::Dart => TestRunner::Dart,
        TestPlanIgnoredChangedTestsFramework::Bun => TestRunner::Bun,
        TestPlanIgnoredChangedTestsFramework::Node => TestRunner::Node,
        TestPlanIgnoredChangedTestsFramework::Jest => TestRunner::Jest,
    }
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

pub fn configured_environment(
    args: &PlanArgs,
    framework: TestFramework,
    config: &NoMistakesConfig,
) -> Result<TestPlanEnvironment> {
    let plan = framework_plan(config, framework);
    let key = normalize_environment(&args.environment);
    for (name, env) in &plan.environments {
        if normalize_environment(name) == key {
            return Ok(env.clone());
        }
    }
    Ok(TestPlanEnvironment {
        groups: default_groups(framework),
        ..TestPlanEnvironment::default()
    })
}

fn normalize_environment(raw: &str) -> String {
    raw.chars()
        .filter(|ch| *ch != '-' && *ch != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

pub fn default_groups(framework: TestFramework) -> Vec<TestPlanGroup> {
    let mut groups = vec![TestPlanGroup {
        type_: TestPlanGroupType::Direct,
        limit: None,
        sample_when_limited: false,
    }];
    if framework == TestFramework::Playwright {
        groups.push(TestPlanGroup {
            type_: TestPlanGroupType::Coverage,
            limit: None,
            sample_when_limited: false,
        });
    }
    groups.push(TestPlanGroup {
        type_: TestPlanGroupType::Dependencies,
        limit: None,
        sample_when_limited: false,
    });
    groups
}

pub fn is_jest_module(
    project: &crate::integration_tests::types::ConfigProject,
    changed: &std::path::Path,
) -> bool {
    use no_mistakes_testing_engine::vitest_project_merge::ModuleExtensions;
    let extensions = project.jest.as_ref().map(|jest| &jest.module_extensions);
    matches!(extensions, Some(ModuleExtensions::Unknown))
        || oxc_span::SourceType::from_path(changed).is_ok()
        || changed.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| {
            matches!(ext, "json" | "node")
                || matches!(extensions, Some(ModuleExtensions::Known(list)) if list.iter().any(|candidate| candidate == ext))
        })
}
