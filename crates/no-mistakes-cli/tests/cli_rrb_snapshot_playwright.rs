use super::check_json_case::case;
use super::check_json_snapshot::assert_saved_fixture;

#[path = "cli_rrb_snapshot_playwright/expressions.rs"]
mod expressions;
#[path = "cli_rrb_snapshot_playwright/registrars.rs"]
mod registrars;

type Case = (&'static str, std::path::PathBuf, std::path::PathBuf);

fn c(label: &'static str, dir: &str, config: &str) -> Case {
    case(label, &format!("test-cases/check-runner/{dir}"), config)
}

#[test]
fn declared_navigation_helpers() {
    let dir = "playwright-test-flow/declared";
    assert_saved_fixture(
        "playwright_test_flow_declared",
        &[
            c("configured", dir, ".no-mistakes.yml"),
            c("unconfigured", dir, "plain.yml"),
        ],
    );
}

#[test]
fn forwarded_rest_page_assertions() {
    assert_saved_fixture(
        "playwright_test_flow_rest_index",
        &[c(
            "rest_index",
            "playwright-test-flow/rest-index",
            ".no-mistakes.yml",
        )],
    );
}

#[test]
fn chained_playwright_ids_keep_members_after_accessors() {
    assert_saved_fixture(
        "playwright_chained_ids",
        &[c(
            "oriole",
            "playwright-unique-test-ids/fixture/oriole-chains",
            ".no-mistakes.yml",
        )],
    );
}

#[test]
fn intercepted_route_coverage_matches_snapshot() {
    assert_saved_fixture(
        "intercepted_route_coverage",
        &[case(
            "modal",
            "test-cases/playwright/intercept-depth",
            "routes.yml",
        )],
    );
}

#[test]
fn selector_coverage_without_next_routes() {
    assert_saved_fixture(
        "playwright_selector_only_coverage",
        &[c(
            "selector_only",
            "playwright-coverage/fixture/selector-only",
            ".no-mistakes.yml",
        )],
    );
}

#[test]
fn playwright_coverage_json_matches_snapshot() {
    let dir = "playwright-coverage/fixture/effort-low";
    assert_saved_fixture(
        "playwright_coverage",
        &[
            c("default_max", dir, ".no-mistakes-default-max.yml"),
            c(
                "static_values",
                "playwright-coverage/fixture/static-values",
                ".no-mistakes.yml",
            ),
            c(
                "selector_follow_ups",
                "playwright-coverage/fixture/selector-follow-ups",
                ".no-mistakes.yml",
            ),
            c("report", dir, ".no-mistakes-report.yml"),
            c("advise", dir, ".no-mistakes-advise.yml"),
            c("ignore", dir, ".no-mistakes-ignore.yml"),
            c(
                "disable_file",
                "playwright-coverage/suppression",
                ".no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn playwright_prefer_test_id_locators_json_matches_snapshot() {
    assert_saved_fixture(
        "playwright_prefer_test_id_locators",
        &[
            c(
                "local",
                "playwright-prefer-test-id-locators/local",
                ".no-mistakes.yml",
            ),
            c(
                "constants",
                "playwright-prefer-test-id-locators/constants",
                ".no-mistakes.yml",
            ),
            c(
                "fail",
                "playwright-prefer-test-id-locators/fixture",
                ".no-mistakes.yml",
            ),
            c(
                "suppression",
                "playwright-prefer-test-id-locators/suppression",
                ".no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn playwright_config_factory_json_matches_snapshot() {
    let dir = "playwright-config-factory/fixture";
    assert_saved_fixture(
        "playwright_config_factory",
        &[
            c("wrapped", dir, "wrapped.yml"),
            c("readonly_call", dir, "readonly-call.yml"),
            c("factory_only", dir, "factory-only.yml"),
            c("mutated", dir, "mutated.yml"),
        ],
    );
}

#[test]
fn playwright_unique_html_ids_json_matches_snapshot() {
    let dir = "playwright-unique-html-ids/fixture/effort-low";
    assert_saved_fixture(
        "playwright_unique_html_ids",
        &[
            c("default_max", dir, ".no-mistakes-default-max.yml"),
            c(
                "static_values",
                "playwright-unique-html-ids/fixture/static-values",
                ".no-mistakes.yml",
            ),
            c("report", dir, ".no-mistakes-report.yml"),
            c("advise", dir, ".no-mistakes-advise.yml"),
            c("ignore", dir, ".no-mistakes-ignore.yml"),
            c("mixed", dir, ".no-mistakes-mixed.yml"),
        ],
    );
}

#[test]
fn playwright_unique_test_ids_json_matches_snapshot() {
    let low = "playwright-unique-test-ids/fixture/effort-low";
    let owned = "playwright-unique-test-ids/fixture/html-id-ownership";
    assert_saved_fixture(
        "playwright_unique_test_ids",
        &[
            c(
                "alias_escape",
                "playwright-unique-test-ids/fixture/alias-escape",
                ".no-mistakes.yml",
            ),
            c("default_max", low, ".no-mistakes-default-max.yml"),
            c(
                "static_values",
                "playwright-unique-test-ids/fixture/static-values",
                ".no-mistakes.yml",
            ),
            c("report", low, ".no-mistakes-report.yml"),
            c("advise", low, ".no-mistakes-advise.yml"),
            c("ignore", low, ".no-mistakes-ignore.yml"),
            c("coverage_report", owned, "coverage-report.yml"),
            c("configured_report", owned, "configured-report.yml"),
            c("component_report", owned, "component-report.yml"),
            c("dedicated_html_report", owned, "dedicated-html-report.yml"),
            c(
                "disable_line",
                "playwright-unique-test-ids/suppression",
                ".no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn playwright_merged_registrar_matches_snapshot() {
    assert_saved_fixture(
        "playwright_merged_registrar",
        &[c(
            "merged",
            "playwright-test-flow/tern-merge",
            ".no-mistakes.yml",
        )],
    );
}

#[test]
fn playwright_test_flow_json_matches_snapshot() {
    super::check_json_snapshot::assert_saved_fixture_checked(
        "playwright_test_flow",
        &[
            c(
                "helpers_issue",
                "playwright-test-flow/helpers",
                ".no-mistakes-issue.yml",
            ),
            c(
                "helpers",
                "playwright-test-flow/helpers",
                ".no-mistakes.yml",
            ),
            c(
                "helpers_default",
                "playwright-test-flow/helpers",
                ".no-mistakes-default.yml",
            ),
            c(
                "helpers_scoped",
                "playwright-test-flow/helpers",
                ".no-mistakes-scoped.yml",
            ),
            c(
                "selection",
                "playwright-selection/fixture",
                ".no-mistakes.yml",
            ),
            c(
                "registration",
                "playwright-test-flow/registration",
                ".no-mistakes.yml",
            ),
            c(
                "navigation_options_default",
                "playwright-test-flow/navigation-options",
                ".no-mistakes-default.yml",
            ),
            c(
                "navigation_options_limit",
                "playwright-test-flow/navigation-options",
                ".no-mistakes-limit.yml",
            ),
            c(
                "navigation_options_patterns",
                "playwright-test-flow/navigation-options",
                ".no-mistakes-patterns.yml",
            ),
            c(
                "navigation_options_both",
                "playwright-test-flow/navigation-options",
                ".no-mistakes-both.yml",
            ),
            c(
                "navigation_options_merged",
                "playwright-test-flow/navigation-options",
                ".no-mistakes-merged.yml",
            ),
            c(
                "navigation_options_anchored",
                "playwright-test-flow/navigation-options",
                ".no-mistakes-anchored.yml",
            ),
            c(
                "navigation_options_multiline",
                "playwright-test-flow/navigation-options",
                ".no-mistakes-multiline.yml",
            ),
            c(
                "actions",
                "playwright-test-flow/actions",
                ".no-mistakes.yml",
            ),
            c(
                "common_statements",
                "playwright-test-flow/common-statements",
                ".no-mistakes.yml",
            ),
            c(
                "common_statements_default",
                "playwright-test-flow/common-statements",
                ".no-mistakes-default.yml",
            ),
            c(
                "common_statements_patterns",
                "playwright-test-flow/common-statements",
                ".no-mistakes-patterns.yml",
            ),
            c("guards", "playwright-test-flow/guards", ".no-mistakes.yml"),
            c(
                "partial_flow_with_coverage",
                "playwright-test-flow/projects",
                ".shared.yml",
            ),
            c(
                "mixed_projects",
                "playwright-test-flow/projects",
                ".mixed.yml",
            ),
            c(
                "explicit_specs",
                "playwright-test-flow/projects",
                ".include.yml",
            ),
            c(
                "unresolved_projects",
                "playwright-test-flow/projects",
                ".no-mistakes.yml",
            ),
            c(
                "batch_input",
                "playwright-test-flow/batch",
                ".no-mistakes.yml",
            ),
            c(
                "cross_file",
                "playwright-test-flow/fixture",
                ".no-mistakes.yml",
            ),
            c(
                "locator_options",
                "playwright-test-flow/locator-options",
                ".no-mistakes.yml",
            ),
            c(
                "registrar_proofs",
                "playwright-test-flow/registrar-proofs",
                ".no-mistakes.yml",
            ),
            c(
                "app_fanout_graph_only",
                "playwright-test-flow/fixture",
                ".no-mistakes-apps.yml",
            ),
            c(
                "per_project",
                "playwright-test-flow/fixture",
                ".no-mistakes-projects.yml",
            ),
            c(
                "missing_test_dir",
                "playwright-test-flow/fixture",
                ".no-mistakes-missing-test-dir.yml",
            ),
            c(
                "scoped_missing_test_dirs",
                "playwright-test-flow/fixture",
                ".no-mistakes-scoped-test-dirs.yml",
            ),
            c(
                "partial_prefix_missing_test_dirs",
                "playwright-test-flow/fixture",
                ".no-mistakes-prefix-test-dirs.yml",
            ),
            c(
                "brace_scoped_missing_test_dirs",
                "playwright-test-flow/fixture",
                ".no-mistakes-brace-test-dirs.yml",
            ),
            c(
                "project_scoped_missing_test_dirs",
                "playwright-test-flow/fixture",
                ".no-mistakes-project-scoped-test-dirs.yml",
            ),
            c(
                "explicit_empty_configs",
                "playwright-test-flow/fixture",
                ".no-mistakes-empty-configs.yml",
            ),
        ],
        &[],
        false,
        &["--include-suppressed"],
        &mut normalize_flow_parser_diagnostics,
    );
}

fn normalize_flow_parser_diagnostics(document: &mut serde_json::Value) {
    for case in document.as_object_mut().unwrap().values_mut() {
        let Some(failures) = case
            .pointer_mut("/report/incomplete")
            .and_then(serde_json::Value::as_array_mut)
        else {
            continue;
        };
        for failure in failures {
            if failure["file"] == "e2e/parse-error.spec.ts" {
                assert_eq!(failure["consumer"], "playwright-test-flow");
                let message = failure["message"].as_str().unwrap();
                assert!(
                    message.contains("Expected `}` but found `EOF`"),
                    "{message}"
                );
                failure["message"] = "<parser diagnostic>".into();
            }
        }
    }
}

#[path = "cli_rrb_snapshot_playwright/diagnostics.rs"]
mod diagnostics;

#[test]
fn playwright_config_arguments_json_matches_snapshot() {
    let root = "test-cases/codebase-analysis/playwright-readonly-validators/fixture";
    assert_saved_fixture(
        "playwright_config_arguments",
        &[
            case("generator", root, ".generator.yml"),
            case("helper", root, ".helper.yml"),
            case("alias", root, ".alias.yml"),
            case("namespace", root, ".namespace.yml"),
            case(
                "primitive_define_config",
                root,
                ".primitive-define-config.yml",
            ),
            case("primitive_helper", root, ".primitive-helper.yml"),
        ],
    );
}

#[test]
fn playwright_computed_accessors_json_matches_snapshot() {
    let root = "test-cases/check-runner/playwright-computed-accessors/fixture";
    assert_saved_fixture(
        "playwright_computed_accessors",
        &[
            case("project_computed", root, ".project-computed.yml"),
            case(
                "project_computed_settled",
                root,
                ".project-computed-settled.yml",
            ),
            case(
                "root_computed_inherited",
                root,
                ".root-computed-inherited.yml",
            ),
            case("root_computed_settled", root, ".root-computed-settled.yml"),
            case("root_computed_empty", root, ".root-computed-empty.yml"),
        ],
    );
}

#[test]
fn declared_navigation_blocks() {
    assert_saved_fixture(
        "playwright_test_flow_blocks",
        &[c(
            "blocks",
            "playwright-test-flow/blocks",
            ".no-mistakes.yml",
        )],
    );
}

#[test]
fn dynamic_flow_bindings() {
    assert_saved_fixture(
        "playwright_test_flow_dynamic",
        &[c(
            "dynamic",
            "playwright-test-flow/dynamic",
            ".no-mistakes.yml",
        )],
    );
}

#[test]
fn flow_proofs() {
    assert_saved_fixture(
        "playwright_test_flow_proofs",
        &[c(
            "proofs",
            "playwright-test-flow/proofs",
            ".no-mistakes.yml",
        )],
    );
}

#[test]
fn navigation_response_status() {
    let dir = "playwright-test-flow/status";
    assert_saved_fixture("playwright_status", &[c("status", dir, ".no-mistakes.yml")]);
}
