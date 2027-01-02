use super::{materialize, run_plan};
use serde_json::json;

fn selected_tests(plan: &serde_json::Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["test_file"].as_str().unwrap())
        .collect()
}

fn plan_case(case: &str, runner: &str, changed: &str) -> serde_json::Value {
    let fixture = materialize("../test-cases/playwright", case);
    run_plan(&[
        "tests",
        "plan",
        runner,
        "--root",
        fixture.path().to_str().unwrap(),
        "--changed-file",
        changed,
        "--full-suite-threshold=off",
        "--format",
        "json",
    ])
}

fn impacted(case: &str, changed: &str) -> serde_json::Value {
    let fixture = materialize("../test-cases/playwright", case);
    run_plan(&[
        "impacted-checks",
        changed,
        "--root",
        fixture.path().to_str().unwrap(),
        "--format",
        "json",
    ])
}

#[test]
fn sveltekit_basics_selects_page_modules_imports_layouts_hooks_and_isolates_siblings() {
    for changed in [
        "src/routes/weather/+page.svelte",
        "src/routes/weather/+page.ts",
        "src/routes/weather/+page.server.ts",
        "src/lib/Badge.svelte",
        "src/lib/format.ts",
        "src/lib/server-data.ts",
    ] {
        let plan = plan_case("sveltekit-basics", "playwright", changed);
        assert_eq!(
            selected_tests(&plan),
            vec!["tests/weather.spec.ts"],
            "{changed}: {plan}"
        );
        assert_eq!(plan["fallback_triggered"], false, "{changed}: {plan}");
    }

    let endpoint = plan_case(
        "sveltekit-basics",
        "playwright",
        "src/routes/forecast/+server.ts",
    );
    assert_eq!(
        selected_tests(&endpoint),
        vec!["tests/forecast.spec.ts"],
        "{endpoint}"
    );

    let sibling = plan_case(
        "sveltekit-basics",
        "playwright",
        "src/routes/other/+page.svelte",
    );
    assert_eq!(
        selected_tests(&sibling),
        vec!["tests/other.spec.ts"],
        "{sibling}"
    );

    for layout in ["src/routes/+layout.svelte", "src/routes/+layout.server.ts"] {
        let plan = plan_case("sveltekit-basics", "playwright", layout);
        assert_eq!(
            selected_tests(&plan),
            vec!["tests/other.spec.ts", "tests/weather.spec.ts"],
            "{layout}: {plan}"
        );
    }

    for hook in ["src/hooks.server.ts", "src/lib/hook-helper.ts"] {
        let plan = plan_case("sveltekit-basics", "playwright", hook);
        assert_eq!(
            selected_tests(&plan),
            vec![
                "tests/forecast.spec.ts",
                "tests/other.spec.ts",
                "tests/weather.spec.ts"
            ],
            "{hook}: {plan}"
        );
    }

    let readme = plan_case("sveltekit-basics", "playwright", "README.md");
    assert!(selected_tests(&readme).is_empty(), "{readme}");
    assert_eq!(readme["fallback_triggered"], false, "{readme}");

    let vitest = plan_case(
        "sveltekit-basics",
        "vitest",
        "src/routes/weather/+page.server.ts",
    );
    assert_eq!(
        selected_tests(&vitest),
        vec!["weather-unit.test.ts"],
        "{vitest}"
    );
    assert_eq!(
        vitest["selected_tests"][0]["reasons"][0]["via"],
        json!(["dependency"])
    );

    let ic_page = impacted("sveltekit-basics", "src/routes/weather/+page.svelte");
    assert!(
        ic_page["checks"].as_array().unwrap().iter().any(|c| {
            c["name"] == "playwright" && c["files"] == json!(["tests/weather.spec.ts"])
        }),
        "{ic_page}"
    );
    let ic_server = impacted("sveltekit-basics", "src/routes/weather/+page.server.ts");
    let check_names: Vec<_> = ic_server["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert!(check_names.contains(&"playwright"), "{ic_server}");
    assert!(check_names.contains(&"vitest"), "{ic_server}");

    let ic_readme = impacted("sveltekit-basics", "README.md");
    assert_eq!(ic_readme["checks"], json!([]), "{ic_readme}");

    let fixture = materialize("../test-cases/playwright", "sveltekit-basics");
    let deps = run_plan(&[
        "dependents",
        "src/routes/weather/+page.svelte",
        "--root",
        fixture.path().to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_eq!(deps["files"][0]["path"], "tests/weather.spec.ts", "{deps}");
    assert_eq!(deps["files"][0]["via"], json!(["route-test"]), "{deps}");

    let project_mode = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        fixture.path().to_str().unwrap(),
        "--config",
        "project-mode.yml",
        "--changed-file",
        "src/lib/format.ts",
        "--full-suite-threshold=off",
        "--format",
        "json",
    ]);
    assert_eq!(
        selected_tests(&project_mode),
        vec!["tests/weather.spec.ts"],
        "{project_mode}"
    );
}

#[test]
fn sveltekit_routing_honors_syntax_and_layout_resets() {
    let cases: &[(&str, &[&str])] = &[
        (
            "src/routes/(app)/dashboard/leaf/+page.svelte",
            &["tests/leaf.spec.ts"],
        ),
        (
            "src/routes/(app)/dashboard/reset-group/+page@(app).svelte",
            &["tests/reset-group.spec.ts"],
        ),
        (
            "src/routes/(app)/dashboard/reset-root/+page@.svelte",
            &["tests/reset-root.spec.ts"],
        ),
        (
            "src/routes/users/[id]/+page.svelte",
            &["tests/users.spec.ts"],
        ),
        (
            "src/routes/[[lang]]/about/+page.svelte",
            &["tests/about-lang.spec.ts", "tests/about-root.spec.ts"],
        ),
        (
            "src/routes/docs/[...slug]/+page.svelte",
            &["tests/docs-deep.spec.ts", "tests/docs-root.spec.ts"],
        ),
        (
            "src/routes/files/[...path]/edit/+page.svelte",
            &["tests/files-edit.spec.ts"],
        ),
        (
            "src/routes/items/[id=int]/+page.svelte",
            &["tests/items.spec.ts"],
        ),
        ("src/params/int.ts", &["tests/items.spec.ts"]),
        (
            "src/routes/[x+2e]well-known/security.txt/+server.ts",
            &["tests/well-known.spec.ts"],
        ),
        (
            "src/routes/archive-[year]/+page.svelte",
            &["tests/archive.spec.ts"],
        ),
        (
            "src/routes/(app)/dashboard/+layout.svelte",
            &["tests/leaf.spec.ts"],
        ),
        (
            "src/routes/(app)/+layout.svelte",
            &["tests/leaf.spec.ts", "tests/reset-group.spec.ts"],
        ),
        (
            "src/routes/+layout.svelte",
            &[
                "tests/about-lang.spec.ts",
                "tests/about-root.spec.ts",
                "tests/archive.spec.ts",
                "tests/docs-deep.spec.ts",
                "tests/docs-root.spec.ts",
                "tests/files-edit.spec.ts",
                "tests/items.spec.ts",
                "tests/leaf.spec.ts",
                "tests/reset-group.spec.ts",
                "tests/reset-root.spec.ts",
                "tests/users.spec.ts",
            ],
        ),
    ];
    for (changed, expected) in cases {
        let plan = plan_case("sveltekit-routing", "playwright", changed);
        assert_eq!(selected_tests(&plan), *expected, "{changed}: {plan}");
    }
    for hook in ["src/hooks.server.ts", "src/hooks.client.ts", "src/hooks.ts"] {
        let plan = plan_case("sveltekit-routing", "playwright", hook);
        let selected = selected_tests(&plan);
        assert!(
            selected.contains(&"tests/reset-root.spec.ts"),
            "{hook}: {plan}"
        );
        assert!(selected.contains(&"tests/leaf.spec.ts"), "{hook}: {plan}");
        if hook != "src/hooks.client.ts" {
            assert!(
                selected.contains(&"tests/well-known.spec.ts"),
                "{hook}: {plan}"
            );
        }
    }
}

#[test]
fn sveltekit_custom_config_routes_hooks_and_base() {
    for changed in [
        "src/pages/status/+page.svelte",
        "src/server-hooks.ts",
        "svelte.config.js",
    ] {
        let plan = plan_case("sveltekit-config", "playwright", changed);
        assert_eq!(
            selected_tests(&plan),
            vec!["tests/status.spec.ts"],
            "{changed}: {plan}"
        );
        assert_eq!(plan["warnings"], json!([]), "{changed}: {plan}");
    }
}

#[test]
fn sveltekit_unreadable_base_widens_with_warning_and_keeps_siblings_isolated() {
    let plan = plan_case(
        "sveltekit-unreadable-base",
        "playwright",
        "src/routes/weather/+page.svelte",
    );
    assert_eq!(
        selected_tests(&plan),
        vec!["tests/mounted.spec.ts", "tests/root.spec.ts"],
        "{plan}"
    );
    assert!(
        plan["warnings"].as_array().unwrap().iter().any(|w| {
            w["type"] == "playwright-sveltekit-config-unreadable" && w["file"] == "svelte.config.js"
        }),
        "{plan}"
    );
    let readme = plan_case("sveltekit-unreadable-base", "playwright", "README.md");
    assert!(selected_tests(&readme).is_empty(), "{readme}");
}

#[test]
fn sveltekit_unreadable_routes_widens_with_warning_and_ignores_readme() {
    for changed in ["custom/routes/weather/+page.svelte", "src/lib/helper.ts"] {
        let plan = plan_case("sveltekit-unreadable-routes", "playwright", changed);
        assert_eq!(
            selected_tests(&plan),
            vec!["tests/weather.spec.ts"],
            "{changed}: {plan}"
        );
        assert!(
            plan["warnings"].as_array().unwrap().iter().any(|w| {
                w["type"] == "playwright-sveltekit-config-unreadable"
                    && w["file"] == "svelte.config.js"
            }),
            "{changed}: {plan}"
        );
    }
    let readme = plan_case("sveltekit-unreadable-routes", "playwright", "README.md");
    assert!(selected_tests(&readme).is_empty(), "{readme}");
}

#[test]
fn sveltekit_root_does_not_claim_next_subpackage() {
    let plan = plan_case(
        "sveltekit-next-subpackage",
        "playwright",
        "web/about/page.tsx",
    );
    assert_eq!(selected_tests(&plan), vec!["web/e2e/a.spec.ts"], "{plan}");
}
