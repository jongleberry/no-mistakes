// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common;

use common::{run, stdout};
use std::path::PathBuf;

fn scope_fixture() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/plan-scope-inventory"),
    )
}

fn regressions_fixture() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/plan-scope-regressions"),
    )
}

fn parse_work_counter(stderr: &str, name: &str) -> u64 {
    parse_work_counter_optional(stderr, name)
        .unwrap_or_else(|| panic!("missing `[work] {name}: ` in stderr:\n{stderr}"))
}

fn parse_work_counter_or_zero(stderr: &str, name: &str) -> u64 {
    parse_work_counter_optional(stderr, name).unwrap_or(0)
}

fn parse_work_counter_optional(stderr: &str, name: &str) -> Option<u64> {
    let prefix = format!("[work] {name}: ");
    stderr.lines().find_map(|line| {
        line.strip_prefix(&prefix).map(|value| {
            value
                .trim()
                .parse()
                .expect("work counter should parse as u64")
        })
    })
}

fn run_plan(args: &[&str]) -> (serde_json::Value, String) {
    let output = run(args);
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    assert!(
        output.status.success(),
        "command failed ({args:?}):\nstderr: {stderr}\nstdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let json: serde_json::Value = serde_json::from_str(&stdout(&output))
        .unwrap_or_else(|err| panic!("invalid JSON ({err}): {}", stdout(&output)));
    (json, stderr)
}

#[test]
fn vitest_baseline_and_narrowed_scope_bound_graph_and_preserve_parity() {
    let root = scope_fixture();
    let root_str = root.to_str().unwrap();

    let (baseline, baseline_err) = run_plan(&[
        "tests",
        "plan",
        "vitest",
        "--root",
        root_str,
        "--changed-file",
        "app/src/core/calc.ts",
        "--format",
        "json",
        "--verbose-timings",
    ]);
    let baseline_nodes = parse_work_counter(&baseline_err, "graph.nodes");
    let baseline_reads = parse_work_counter_or_zero(&baseline_err, "source.reads");

    assert_eq!(baseline["inventory"]["scope"], "projects", "{baseline:#}");
    assert_eq!(
        baseline["inventory"]["sources"]["imports"], 1,
        "{baseline:#}"
    );
    assert!(
        baseline["inventory"]["skipped_files"].as_u64().unwrap() >= 3,
        "{baseline:#}"
    );
    assert_eq!(
        baseline["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["app/src/core/calc.test.ts"]
    );

    let (narrowed, narrowed_err) = run_plan(&[
        "tests",
        "plan",
        "vitest",
        "--root",
        root_str,
        "--config",
        ".no-mistakes.narrowed.yml",
        "--changed-file",
        "app/src/core/calc.ts",
        "--format",
        "json",
        "--verbose-timings",
    ]);
    let narrowed_nodes = parse_work_counter(&narrowed_err, "graph.nodes");
    let narrowed_reads = parse_work_counter_or_zero(&narrowed_err, "source.reads");

    assert!(
        narrowed_nodes < baseline_nodes,
        "expected narrowed graph.nodes ({narrowed_nodes}) < baseline ({baseline_nodes})"
    );
    assert!(
        narrowed_reads < baseline_reads,
        "expected narrowed source.reads ({narrowed_reads}) < baseline ({baseline_reads})"
    );
    assert!(
        narrowed["inventory"]["total_files"].as_u64().unwrap()
            < baseline["inventory"]["total_files"].as_u64().unwrap(),
        "{narrowed:#} vs {baseline:#}"
    );
    assert_eq!(
        narrowed["inventory"]["projects"],
        serde_json::json!([
            { "name": "api", "files": 0 },
            { "name": "app", "files": 2 }
        ]),
        "{narrowed:#}"
    );
    assert!(
        narrowed["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| {
                warning["type"] == "project-include-empty"
                    && warning["message"].as_str().unwrap_or("").contains("api")
            }),
        "{narrowed:#}"
    );

    // Parity: in-scope plan output fields remain identical when unrelated scope narrows.
    assert_eq!(narrowed["changed_files"], baseline["changed_files"]);
    assert_eq!(narrowed["selected_tests"], baseline["selected_tests"]);
    assert_eq!(narrowed["groups"], baseline["groups"]);
    assert_eq!(narrowed["execution_targets"], baseline["execution_targets"]);
    assert_eq!(
        narrowed["fallback_triggered"],
        baseline["fallback_triggered"]
    );
    assert_eq!(narrowed["fallback_reason"], baseline["fallback_reason"]);
}

#[test]
fn scoped_plan_follows_imported_shared_files_and_ignores_unrelated_or_skipped() {
    let root = scope_fixture();
    let root_str = root.to_str().unwrap();

    let (shared_imported, _) = run_plan(&[
        "tests",
        "plan",
        "vitest",
        "--root",
        root_str,
        "--changed-file",
        "shared/format.ts",
        "--format",
        "json",
    ]);
    assert_eq!(
        shared_imported["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["app/src/core/calc.test.ts"]
    );

    for excluded_path in [
        "shared/unused.ts",
        "unrelated/noise-a.ts",
        "api/migrations/001_init.ts",
        "archive/legacy.ts",
    ] {
        let (plan, _) = run_plan(&[
            "tests",
            "plan",
            "vitest",
            "--root",
            root_str,
            "--changed-file",
            excluded_path,
            "--format",
            "json",
        ]);
        assert!(
            plan["selected_tests"].as_array().unwrap().is_empty(),
            "{excluded_path} should select no tests: {plan:#}"
        );
    }
}

#[test]
fn playwright_baseline_and_narrowed_scope_shrink_graph_and_render_explain_inventory() {
    let root = scope_fixture();
    let root_str = root.to_str().unwrap();

    let (baseline, baseline_err) = run_plan(&[
        "tests",
        "plan", "playwright",
        "--full-suite-threshold=off",
        "--root",
        root_str,
        "--changed-file",
        "e2e/home.spec.ts",
        "--format",
        "json",
        "--verbose-timings",
    ]);
    let baseline_nodes = parse_work_counter(&baseline_err, "graph.nodes");
    let baseline_reads = parse_work_counter_or_zero(&baseline_err, "source.reads");

    let (narrowed, narrowed_err) = run_plan(&[
        "tests",
        "plan", "playwright",
        "--full-suite-threshold=off",
        "--root",
        root_str,
        "--config",
        ".no-mistakes.narrowed.yml",
        "--changed-file",
        "e2e/home.spec.ts",
        "--format",
        "json",
        "--verbose-timings",
    ]);
    let narrowed_nodes = parse_work_counter(&narrowed_err, "graph.nodes");
    let narrowed_reads = parse_work_counter_or_zero(&narrowed_err, "source.reads");

    assert!(
        narrowed_nodes < baseline_nodes,
        "{narrowed_nodes} vs {baseline_nodes}"
    );
    assert!(
        narrowed_reads < baseline_reads,
        "{narrowed_reads} vs {baseline_reads}"
    );
    assert_eq!(narrowed["selected_tests"], baseline["selected_tests"]);
    assert_eq!(
        narrowed["selected_tests"][0]["test_file"],
        "e2e/home.spec.ts"
    );

    let explain = run(&[
        "tests",
        "plan", "vitest",
        "--full-suite-threshold=off",
        "--root",
        root_str,
        "--changed-file",
        "app/src/core/calc.ts",
        "--format",
        "explain",
    ]);
    assert!(explain.status.success());
    let explain_out = stdout(&explain);
    assert!(
        explain_out.contains("Inventory (projects): "),
        "{explain_out}"
    );
}

#[test]
fn impacted_checks_generic_entrypoints_stay_reachable_and_vitest_env_globs_apply() {
    let root = regressions_fixture();
    let root_str = root.to_str().unwrap();

    let (checks, _) = run_plan(&[
        "impacted-checks",
        "--generic-only",
        "--root",
        root_str,
        "--changed-file",
        "web/src/billing.ts",
        "--format",
        "json",
    ]);
    let names: Vec<&str> = checks["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|check| check["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"verify-script"), "{checks:#}");
    assert!(names.contains(&"verify-tools"), "{checks:#}");

    let (vitest_env, _) = run_plan(&[
        "tests",
        "plan",
        "vitest",
        "--root",
        root_str,
        "--environment",
        "ci",
        "--changed-file",
        "web/src/billing.ts",
        "--format",
        "json",
    ]);
    // The environment's `./unit/**` exclude reads as `unit/**`.
    assert_eq!(
        vitest_env["selected_tests"],
        serde_json::json!([]),
        "{vitest_env:#}"
    );
}

#[test]
fn playwright_frontend_root_and_deleted_skipped_resources_behave_consistently() {
    let root = regressions_fixture();
    let root_str = root.to_str().unwrap();

    let (pw, _) = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--changed-file",
        "web/app/users/page.tsx",
        "--format",
        "json",
    ]);
    assert_eq!(
        pw["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["e2e/users.spec.ts"],
        "{pw:#}"
    );

    let deleted_diff = root.join("deleted-skipped.diff");
    let (deleted_plan, _) = run_plan(&[
        "tests",
        "plan",
        "--root",
        root_str,
        "--diff",
        deleted_diff.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(
        deleted_plan["selected_tests"]
            .as_array()
            .unwrap()
            .is_empty(),
        "deleted file under skipDirectories must not trigger tests: {deleted_plan:#}"
    );
}

#[test]
fn playwright_explicit_roots_override_nextjs_default_selector_root() {
    let root = regressions_fixture();
    let root_str = root.to_str().unwrap();

    let (route_plan, _) = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--config",
        ".no-mistakes.playwright-explicit.yml",
        "--changed-file",
        "web/app/users/page.tsx",
        "--format",
        "json",
    ]);
    assert_eq!(
        route_plan["selected_tests"][0]["test_file"], "e2e/users.spec.ts",
        "{route_plan:#}"
    );
    // Inventory includes web/src/billing.ts (projects: 1), e2e specs (runner_tests: 2),
    // web/app/users/page.tsx + web/components/SaveButton.tsx (framework_scope: 2),
    // and their Playwright config. The unreferenced web/scripts/seed.ts stays outside.
    assert_eq!(
        route_plan["inventory"]["sources"]["framework_scope"], 2,
        "{route_plan:#}"
    );
    assert_eq!(route_plan["inventory"]["sources"]["runner_setups"], 1);
    assert_eq!(route_plan["inventory"]["total_files"], 6, "{route_plan:#}");

    let (selector_plan, _) = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--config",
        ".no-mistakes.playwright-explicit.yml",
        "--changed-file",
        "web/components/SaveButton.tsx",
        "--format",
        "json",
    ]);
    assert_eq!(
        selector_plan["selected_tests"][0]["test_file"], "e2e/save.spec.ts",
        "{selector_plan:#}"
    );
}

/// The scoped plan reads only the files it reaches. One that it does not reach
/// has no imports in the graph, so the tests behind it are left out silently.
#[test]
fn a_project_scope_follows_import_equals_and_module_urls_out_of_the_project() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/plan-scope-module-references"),
    );
    let selected = |config: &str, changed: &str| {
        let (plan, _) = run_plan(&[
            "tests",
            "plan",
            "vitest",
            "--root",
            root.to_str().unwrap(),
            "--config",
            config,
            "--changed-file",
            changed,
            "--format",
            "json",
        ]);
        let tests = plan["selected_tests"].as_array().unwrap().iter();
        let files = tests.map(|test| test["test_file"].as_str().unwrap().to_owned());
        (plan["inventory"]["scope"].clone(), files.collect::<Vec<_>>())
    };
    for (changed, test) in [
        ("shared/rates.ts", "app/src/total.test.ts"),
        ("workers/pixels.ts", "app/src/resize.test.ts"),
        ("workers/edges.ts", "app/src/crop.test.ts"),
        ("workers/levels.ts", "app/src/mask.test.ts"),
        // The first is imported by the built worker, the second by its source.
        ("workers/baked.js", "app/src/blend.test.ts"),
        ("workers/curve.ts", "app/src/blend.test.ts"),
        ("packages/tint/src/hue.ts", "app/src/tint.test.ts"),
    ] {
        for (config, scope) in [
            (".no-mistakes.yml", "projects"),
            (".no-mistakes.repository.yml", "repository"),
        ] {
            let expected = (serde_json::json!(scope), vec![test.to_owned()]);
            assert_eq!(selected(config, changed), expected, "{changed}");
        }
    }
}
