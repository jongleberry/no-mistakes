use super::{common, materialize, run_plan};
use serde_json::json;

fn selected_tests(plan: &serde_json::Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["test_file"].as_str().unwrap())
        .collect()
}

fn plan_case(case: &str, changed: &str) -> serde_json::Value {
    let fixture = materialize("../test-cases/playwright", case);
    run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        fixture.path().to_str().unwrap(),
        "--changed-file",
        changed,
        "--full-suite-threshold=off",
        "--format",
        "json",
    ])
}

#[test]
fn sveltekit_post_init_writes_in_esm_and_cjs_widen_with_warning() {
    let esm = plan_case("sveltekit-post-init-esm", "src/routes/weather/+page.svelte");
    assert_eq!(selected_tests(&esm), vec!["tests/mounted.spec.ts"], "{esm}");
    assert!(
        esm["warnings"].as_array().unwrap().iter().any(|w| {
            w["type"] == "playwright-sveltekit-config-unreadable" && w["file"] == "svelte.config.js"
        }),
        "{esm}"
    );

    let cjs = plan_case(
        "sveltekit-post-init-cjs",
        "custom/routes/weather/+page.svelte",
    );
    assert_eq!(selected_tests(&cjs), vec!["tests/weather.spec.ts"], "{cjs}");
    assert!(
        cjs["warnings"].as_array().unwrap().iter().any(|w| {
            w["type"] == "playwright-sveltekit-config-unreadable"
                && w["file"] == "svelte.config.cjs"
        }),
        "{cjs}"
    );
}

#[test]
fn sveltekit_multi_apps_keep_nextjs_frontend_settings() {
    let cases = [
        ("app/home/page.tsx", vec!["tests/home.spec.ts"]),
        (
            "apps/kit-a/src/routes/alpha/+page.svelte",
            vec!["tests/alpha.spec.ts"],
        ),
        (
            "apps/kit-b/src/routes/beta/+page.svelte",
            vec!["tests/beta.spec.ts"],
        ),
    ];
    for (changed, expected) in cases {
        let plan = plan_case("sveltekit-multi-with-next", changed);
        assert_eq!(selected_tests(&plan), expected, "{changed}: {plan}");
    }
}

#[test]
fn sveltekit_unreadable_params_and_extensions_widen_matching() {
    let cases = [
        ("custom/matchers/int.mts", vec!["tests/items.spec.ts"]),
        (
            "src/routes/items/[id=int]/+page.server.mts",
            vec!["tests/items.spec.ts"],
        ),
        ("src/routes/docs/+page.svx", vec!["tests/docs.spec.ts"]),
    ];
    for (changed, expected) in cases {
        let plan = plan_case("sveltekit-unreadable-params-exts", changed);
        assert_eq!(selected_tests(&plan), expected, "{changed}: {plan}");
        assert!(
            plan["warnings"].as_array().unwrap().iter().any(|w| {
                w["type"] == "playwright-sveltekit-config-unreadable"
                    && w["file"] == "svelte.config.js"
            }),
            "{changed}: {plan}"
        );
    }
    let readme = plan_case("sveltekit-unreadable-params-exts", "README.md");
    assert!(selected_tests(&readme).is_empty(), "{readme}");
}

#[test]
fn plain_svelte_dynamic_config_is_not_treated_as_sveltekit() {
    let plan = plan_case("svelte-plain-dynamic-config", "src/App.svelte");
    assert_eq!(plan["warnings"], json!([]), "{plan}");
}

#[test]
fn sveltekit_inline_mismatch_does_not_match_or_cover_route() {
    let plan = plan_case(
        "sveltekit-inline-mismatch",
        "src/routes/archive-[year]/+page.svelte",
    );
    assert!(selected_tests(&plan).is_empty(), "{plan}");

    let fixture = materialize("../test-cases/playwright", "sveltekit-inline-mismatch");
    let check = common::run(&[
        "playwright",
        "check",
        "--root",
        fixture.path().to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(
        check.status.code(),
        Some(1),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&check.stdout),
        String::from_utf8_lossy(&check.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&common::stdout(&check)).unwrap();
    assert_eq!(report["summary"]["uncoveredRoutes"], 1, "{report}");
    let routes = report["routes"].as_array().unwrap();
    assert!(
        routes
            .iter()
            .any(|r| r["route"] == "/archive-[year]" && r["covered"] == false),
        "{report}"
    );
}

#[test]
fn sveltekit_unreadable_base_reports_sveltekit_warning_in_edges_and_check() {
    let fixture = materialize("../test-cases/playwright", "sveltekit-unreadable-base");
    let root = fixture.path().to_str().unwrap();

    let edges = run_plan(&["playwright", "edges", "--root", root, "--json"]);
    let edge_warnings = edges["nextConfigWarnings"].as_array().unwrap();
    assert!(
        edge_warnings
            .iter()
            .any(|w| w.as_str().is_some_and(|s| s.contains("SvelteKit routing settings"))),
        "{edges}"
    );
    assert!(
        !edge_warnings
            .iter()
            .any(|w| w.as_str().is_some_and(|s| s.contains("Next.js redirect or rewrite"))),
        "{edges}"
    );

    let check = common::run(&["playwright", "check", "--root", root, "--json"]);
    let report: serde_json::Value = serde_json::from_str(&common::stdout(&check)).unwrap();
    let check_warnings = report["nextConfigWarnings"].as_array().unwrap();
    assert!(
        check_warnings
            .iter()
            .any(|w| w.as_str().is_some_and(|s| s.contains("SvelteKit routing settings"))),
        "{report}"
    );
    assert!(
        !check_warnings
            .iter()
            .any(|w| w.as_str().is_some_and(|s| s.contains("Next.js redirect or rewrite"))),
        "{report}"
    );
}
