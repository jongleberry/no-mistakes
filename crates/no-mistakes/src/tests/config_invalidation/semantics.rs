use super::super::TestFramework;
use no_mistakes::config::v2::schema::{
    EffectKindConfig, FilesystemConfig, InfraConfig, NoMistakesConfig, PlaywrightTestConfig,
    Project, ProjectType, QueueConfig, QueuesTopLevelConfig, ReactTraitsConfig, RewriteRule,
    RuleDef, TestPlanFrameworkConfig, VitestConfig,
};
use std::collections::{BTreeMap, BTreeSet};

const DYNAMIC_IMPORT_RULE: &str = "test-no-unmocked-dynamic-imports";

pub(super) fn framework_semantics_changed(
    before: &NoMistakesConfig,
    after: &NoMistakesConfig,
    framework: TestFramework,
) -> bool {
    (super::super::prepared_plan::javascript_dependency_framework(Some(framework))
        && before.test_plan.json_assets != after.test_plan.json_assets)
        || framework_test_plan(before, framework) != framework_test_plan(after, framework)
        || framework_tests(before, framework) != framework_tests(after, framework)
        || framework_trigger_projects(before, framework)
            != framework_trigger_projects(after, framework)
        || global_graph_semantics(before) != global_graph_semantics(after)
}

fn framework_test_plan(
    config: &NoMistakesConfig,
    framework: TestFramework,
) -> TestPlanFrameworkConfig {
    let mut plan = match framework {
        TestFramework::Dotnet => config.test_plan.dotnet.clone(),
        TestFramework::Playwright => config.test_plan.playwright.clone(),
        TestFramework::Vitest => config.test_plan.vitest.clone(),
        TestFramework::Swift => config.test_plan.swift.clone(),
        TestFramework::Python => config.test_plan.python.clone(),
        TestFramework::Go => config.test_plan.go.clone(),
        TestFramework::Cargo => config.test_plan.cargo.clone(),
        TestFramework::Rails => config.test_plan.rails.clone(),
        TestFramework::Php => config.test_plan.php.clone(),
        TestFramework::Java => config.test_plan.java.clone(),
        TestFramework::Kotlin => config.test_plan.kotlin.clone(),
        TestFramework::Elixir => config.test_plan.elixir.clone(),
        TestFramework::Dart => config.test_plan.dart.clone(),
        TestFramework::Bun => config.test_plan.bun.clone(),
        TestFramework::Node => config.test_plan.node.clone(),
        TestFramework::Jest => config.test_plan.jest.clone(),
    };
    // Compatibility warning bookkeeping is not behavior.
    plan.deprecated_dependencies_key = false;
    plan
}

fn framework_tests(config: &NoMistakesConfig, framework: TestFramework) -> serde_json::Value {
    match framework {
        TestFramework::Dotnet => serde_json::to_value(&config.tests.dotnet),
        TestFramework::Playwright => serde_json::to_value(&config.tests.playwright),
        // Vitest discovery reserves Playwright-owned paths before it applies
        // fallback matching, so ownership config changes require a fresh plan.
        TestFramework::Vitest => {
            serde_json::to_value((&config.tests.vitest, playwright_discovery_ownership(config)))
        }
        TestFramework::Swift => serde_json::to_value(&config.tests.swift),
        TestFramework::Python => serde_json::to_value(&config.tests.python),
        TestFramework::Go => serde_json::to_value(&config.tests.go),
        TestFramework::Cargo => serde_json::to_value(&config.tests.rust),
        TestFramework::Rails => serde_json::to_value(&config.tests.rails),
        TestFramework::Php => serde_json::to_value(&config.tests.php),
        TestFramework::Java => serde_json::to_value(&config.tests.java),
        TestFramework::Kotlin => serde_json::to_value(&config.tests.kotlin),
        TestFramework::Elixir => serde_json::to_value(&config.tests.elixir),
        TestFramework::Dart => serde_json::to_value(&config.tests.dart),
        TestFramework::Bun => serde_json::to_value(&config.tests.bun),
        TestFramework::Node => serde_json::to_value(&config.tests.node),
        TestFramework::Jest => serde_json::to_value(&config.tests.jest),
    }
    .expect("test configuration must serialize")
}

fn playwright_discovery_ownership(config: &NoMistakesConfig) -> serde_json::Value {
    serde_json::json!({
        "configs": &config.tests.playwright.configs,
        "projects": config.tests.playwright.projects.iter().filter(|(_, policy)| {
            !policy.include.is_empty()
        }).map(|(name, policy)| {
            serde_json::json!({
                "name": name,
                "include": &policy.include,
                "exclude": &policy.exclude,
            })
        }).collect::<Vec<_>>(),
    })
}

fn framework_trigger_projects(
    config: &NoMistakesConfig,
    framework: TestFramework,
) -> Vec<(&str, Option<&Project>)> {
    let plan = match framework {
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
    };
    plan.full_suite_triggers
        .projects
        .keys()
        .map(|name| (name.as_str(), config.projects.get(name)))
        .collect()
}

include!("graph_semantics.rs");
