//! Detect which test frameworks a repo uses for test planning and impacted checks.

use no_mistakes_core::config::v2::schema::{NoMistakesConfig, TestPlanFrameworkConfig};
use no_mistakes_core::tests::TestFramework;
use std::path::{Path, PathBuf};

/// A framework is "present" when it is explicitly configured or its config file
/// exists at the repo root (matching how `tests plan` discovers frameworks).
pub(crate) fn framework_present(
    root: &Path,
    config: &NoMistakesConfig,
    framework: TestFramework,
    visible_paths: &[PathBuf],
) -> bool {
    match framework {
        TestFramework::Dotnet => dotnet_present(config),
        TestFramework::Vitest => vitest_present(root, config, visible_paths),
        TestFramework::Playwright => playwright_present(root, config, visible_paths),
        TestFramework::Swift => swift_present(config),
        TestFramework::Python => {
            nonempty_or_plan(&config.tests.python.packages, &config.test_plan.python)
        }
        TestFramework::Go => nonempty_or_plan(&config.tests.go.modules, &config.test_plan.go),
        TestFramework::Cargo => {
            nonempty_or_plan(&config.tests.rust.packages, &config.test_plan.cargo)
        }
        TestFramework::Rails => nonempty_or_plan(&config.tests.rails.apps, &config.test_plan.rails),
        TestFramework::Php => nonempty_or_plan(&config.tests.php.apps, &config.test_plan.php),
        TestFramework::Java => {
            nonempty_or_plan(&config.tests.java.packages, &config.test_plan.java)
        }
        TestFramework::Kotlin => {
            nonempty_or_plan(&config.tests.kotlin.packages, &config.test_plan.kotlin)
        }
        TestFramework::Elixir => {
            nonempty_or_plan(&config.tests.elixir.apps, &config.test_plan.elixir)
        }
        TestFramework::Dart => {
            nonempty_or_plan(&config.tests.dart.packages, &config.test_plan.dart)
        }
        TestFramework::Bun => {
            config.tests.bun.configs.is_some() || !config.tests.bun.projects.is_empty()
        }
        TestFramework::Node => !config.tests.node.projects.is_empty(),
        TestFramework::Jest => jest_present(config),
    }
}

pub(crate) fn configured_test_frameworks(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &[PathBuf],
) -> Vec<TestFramework> {
    all_test_frameworks()
        .into_iter()
        .filter(|framework| runner_configured(root, config, *framework, visible_paths))
        .collect()
}

pub(crate) fn all_test_frameworks() -> [TestFramework; 16] {
    [
        TestFramework::Dotnet,
        TestFramework::Vitest,
        TestFramework::Playwright,
        TestFramework::Swift,
        TestFramework::Python,
        TestFramework::Go,
        TestFramework::Cargo,
        TestFramework::Rails,
        TestFramework::Php,
        TestFramework::Java,
        TestFramework::Kotlin,
        TestFramework::Elixir,
        TestFramework::Dart,
        TestFramework::Bun,
        TestFramework::Node,
        TestFramework::Jest,
    ]
}

fn runner_configured(
    root: &Path,
    config: &NoMistakesConfig,
    framework: TestFramework,
    visible_paths: &[PathBuf],
) -> bool {
    framework_present(root, config, framework, visible_paths)
        || test_plan_configured(test_plan_for(config, framework))
}

fn test_plan_for<'a>(
    config: &'a NoMistakesConfig,
    framework: TestFramework,
) -> &'a TestPlanFrameworkConfig {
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

fn nonempty_or_plan<T>(items: &[T], plan: &TestPlanFrameworkConfig) -> bool {
    !items.is_empty() || test_plan_configured(plan)
}

fn dotnet_present(config: &NoMistakesConfig) -> bool {
    let c = &config.tests.dotnet;
    !c.projects.is_empty()
        || !c.solutions.is_empty()
        || test_plan_configured(&config.test_plan.dotnet)
}

fn vitest_present(root: &Path, config: &NoMistakesConfig, visible_paths: &[PathBuf]) -> bool {
    let c = &config.tests.vitest;
    c.configs.is_some()
        || !c.projects.is_empty()
        || test_plan_configured(&config.test_plan.vitest)
        // Only `vitest.config.*` proves Vitest — a bare `vite.config.*`
        // may belong to a Vite app that uses Jest/Mocha.
        || config_file_present(root, "vitest.config", visible_paths)
}

fn playwright_present(root: &Path, config: &NoMistakesConfig, visible_paths: &[PathBuf]) -> bool {
    let c = &config.tests.playwright;
    c.configs.is_some()
        || !c.projects.is_empty()
        || test_plan_configured(&config.test_plan.playwright)
        || config_file_present(root, "playwright.config", visible_paths)
}

fn swift_present(config: &NoMistakesConfig) -> bool {
    let c = &config.tests.swift;
    !c.packages.is_empty()
        || !c.projects.is_empty()
        || !c.xcode.is_empty()
        || test_plan_configured(&config.test_plan.swift)
}

fn jest_present(config: &NoMistakesConfig) -> bool {
    let c = &config.tests.jest;
    c.configs.is_some() || !c.projects.is_empty() || test_plan_configured(&config.test_plan.jest)
}

/// True when the framework has any `testPlan` configuration — environments or
/// full-suite (dependency) triggers — that `tests plan` would act on.
fn test_plan_configured(plan: &TestPlanFrameworkConfig) -> bool {
    !plan.environments.is_empty()
        || !plan.full_suite_triggers.projects.is_empty()
        || !plan.full_suite_triggers.triggers.is_empty()
        || !plan.full_suite_triggers.ignore_changed_tests.is_empty()
        || plan.deprecated_dependencies_key
}

fn config_file_present(root: &Path, stem: &str, visible_paths: &[PathBuf]) -> bool {
    const EXTENSIONS: &[&str] = &["ts", "mts", "cts", "js", "mjs", "cjs"];
    let candidates = EXTENSIONS.iter().map(|ext| {
        no_mistakes_core::codebase::ts_resolver::normalize_path(
            &no_mistakes_invocation::RepoPath::resolve_os_path(root, &format!("{stem}.{ext}")),
        )
    });
    !no_mistakes_core::codebase::ts_resolver::visible_candidates(candidates, visible_paths)
        .is_empty()
}
