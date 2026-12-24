#[path = "cli_test_plan_fallback/deleted_helpers.rs"]
mod deleted_helpers;

use crate::common;

use common::{fixture, run, stdout};

#[test]
fn test_plan_vitest_project_dependency_fallback_honors_file_limit() {
    let root = fixture("test-plan-config");
    let output = run(&[
        "test",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "web/app/page.tsx",
        "--limit-files",
        "1",
        "--json",
    ]);

    assert!(output.status.success());
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], true);
    assert!(plan["fallback_reason"]
        .as_str()
        .unwrap()
        .contains("web project dependency changed"));
    assert_eq!(plan["selected_tests"].as_array().unwrap().len(), 1);
    assert_eq!(plan["groups"][0]["type"], "dependencies");
    assert_eq!(plan["groups"][0]["selected"].as_array().unwrap().len(), 1);
    assert_eq!(plan["groups"][0]["limit"], 1);
    assert_eq!(plan["groups"][0]["remaining"], 1);
}

#[test]
fn test_plan_vitest_project_dependency_fallback_clamps_reported_limit() {
    let root = fixture("test-plan-config");
    let output = run(&[
        "test",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "web/app/page.tsx",
        "--limit-files",
        "10",
        "--json",
    ]);

    assert!(output.status.success());
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], true);
    assert_eq!(plan["selected_tests"].as_array().unwrap().len(), 2);
    assert_eq!(plan["groups"][0]["limit"], 2);
    assert_eq!(plan["groups"][0]["remaining"], 0);
}

#[test]
fn test_plan_vitest_project_dependency_fallback_honors_percent_limit() {
    let root = fixture("test-plan-config");
    let output = run(&[
        "test",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "web/app/page.tsx",
        "--limit-percent",
        "50",
        "--json",
    ]);

    assert!(output.status.success());
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], true);
    assert_eq!(plan["selected_tests"].as_array().unwrap().len(), 1);
    assert_eq!(plan["groups"][0]["limit"], 1);
    assert_eq!(plan["groups"][0]["remaining"], 1);
}

#[test]
fn test_plan_vitest_all_environment_honors_limit_override() {
    let root = fixture("test-plan-config");
    let output = run(&[
        "test",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "source.ts",
        "--environment",
        "all",
        "--limit-files",
        "1",
        "--json",
    ]);

    assert!(output.status.success());
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], true);
    assert_eq!(plan["groups"][0]["type"], "all");
    assert_eq!(plan["selected_tests"].as_array().unwrap().len(), 1);
    assert_eq!(plan["groups"][0]["selected"].as_array().unwrap().len(), 1);
    assert_eq!(plan["groups"][0]["limit"], 1);
    assert_eq!(plan["groups"][0]["remaining"], 1);
}

#[test]
fn test_plan_playwright_dependency_can_ignore_changed_vitest_tests() {
    let root = fixture("test-plan-ignore-changed-tests");
    let output = run(&[
        "test",
        "plan",
        "playwright",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "cloudflare-worker/src/__tests__/index.routing.backend-cache.mock.test.mts",
        "--changed-file",
        ".github/workflows/static-code-analysis.test.mts",
        "--json",
    ]);

    assert!(output.status.success());
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], false);
    assert!(plan["fallback_reason"].is_null());
    assert!(plan["selected_tests"].as_array().unwrap().is_empty());
}

#[test]
fn test_plan_playwright_dependency_still_triggers_for_non_test_project_file() {
    let root = fixture("test-plan-ignore-changed-tests");
    let output = run(&[
        "test",
        "plan",
        "playwright",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "cloudflare-worker/src/index.mts",
        "--json",
    ]);

    assert!(output.status.success());
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], true);
    assert!(plan["fallback_reason"]
        .as_str()
        .unwrap()
        .contains("cloudflare-worker project dependency changed"));
    assert_eq!(plan["selected_tests"].as_array().unwrap().len(), 1);
    assert_eq!(plan["groups"][0]["type"], "dependencies");
    assert_eq!(plan["groups"][0]["limit"], 1);
    assert_eq!(plan["groups"][0]["remaining"], 1);
}

/// Each plan of the fixture ignores the changed tests of one other framework.
fn assert_ignores_only_the_other_test(config: &str, plans: &[(&str, &str)]) {
    let root = fixture("test-plan-ignore-every-framework");
    for (framework, ignored_test) in plans {
        for (changed, starts_suite) in [(*ignored_test, false), ("shared/prices.json", true)] {
            let output = run(&[
                "tests",
                "plan",
                framework,
                "--root",
                root.to_str().unwrap(),
                "--config",
                config,
                "--changed-file",
                changed,
                "--json",
            ]);

            assert!(output.status.success(), "{framework}: {output:?}");
            let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
            assert_eq!(
                plan["fallback_triggered"], starts_suite,
                "{framework}, {changed}: {plan:#}"
            );
        }
    }
}

#[test]
fn test_plan_can_ignore_the_changed_tests_of_every_framework() {
    assert_ignores_only_the_other_test(
        ".no-mistakes.yml",
        &[
            ("vitest", "python/tests/test_cart.py"),
            ("playwright", "web/unit/cart.test.ts"),
            ("jest", "web/e2e/cart.spec.ts"),
            ("bun", "web/legacy/cart.test.ts"),
            ("node", "tools/bun/cart.test.ts"),
            ("python", "tools/node/cart.test.mjs"),
            ("go", "dotnet/Cart.Checks/CartChecks.cs"),
            ("cargo", "swift/Checks/CartChecks.swift"),
            ("rails", "rust/tests/cart.rs"),
            ("php", "go/cart_test.go"),
            ("java", "php/tests/CartTest.php"),
            ("kotlin", "java/src/test/java/CartTest.java"),
            ("elixir", "kotlin/src/test/kotlin/CartTest.kt"),
            ("dart", "elixir/test/cart_test.exs"),
            ("swift", "dart/test/cart_test.dart"),
            ("dotnet", "rails/spec/cart_spec.rb"),
        ],
    );
}

#[test]
fn test_plan_ignores_changed_tests_that_a_runner_config_owns() {
    assert_ignores_only_the_other_test(
        "configs.yml",
        &[
            ("playwright", "web/unit/cart.test.ts"),
            ("jest", "web/e2e/cart.spec.ts"),
            ("bun", "web/legacy/cart.test.ts"),
            ("node", "tools/bun/cart.test.ts"),
        ],
    );
}
