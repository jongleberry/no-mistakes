//! A Playwright rule whose config cannot be loaded must not change what any
//! other rule reports (#8570).

use super::check_json_snapshot;
use std::path::PathBuf;

fn saved(tree: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(tree),
    )
}

/// Run `config` with and without the unloadable Playwright setup and require
/// the same findings, warnings, and advisories from both.
fn assert_unchanged(name: &str, tree: &str, config: &str) {
    let root = saved(tree);
    let report = check_json_snapshot::assert_saved_fixture_report(
        name,
        &[
            ("without-playwright", root.clone(), root.join(config)),
            (
                "playwright-config-missing",
                root.clone(),
                root.join("playwright-unloadable.yml"),
            ),
        ],
        &[],
        &[],
    );
    let without = &report["without-playwright"]["report"];
    let broken = &report["playwright-config-missing"]["report"];
    for category in ["rules", "warnings", "advisories"] {
        assert_eq!(without[category], broken[category], "{name}: {category}");
    }
    assert!(
        broken["incomplete"]
            .as_array()
            .is_some_and(|entries| entries
                .iter()
                .any(|entry| entry["consumer"] == "playwright-coverage")),
        "{name}: the Playwright setup failure must still be reported"
    );
}

#[test]
fn server_route_client_boundary_keeps_its_findings() {
    assert_unchanged(
        "playwright_setup_failure_server_route_client_boundary",
        "test-cases/rules/server-route-client-boundary/ordinary",
        "default.yml",
    );
}

#[test]
fn forbidden_lint_suppressions_keeps_its_findings() {
    assert_unchanged(
        "playwright_setup_failure_forbidden_lint_suppressions",
        "test-cases/rules/forbidden-lint-suppressions/fixture",
        "default.yml",
    );
}

#[test]
fn lint_rule_enforcement_gains_no_findings() {
    assert_unchanged(
        "playwright_setup_failure_lint_rule_enforcement",
        "test-cases/rules/lint-rule-enforcement/fixture",
        "oxlint.yml",
    );
}

#[test]
fn required_companion_imports_keeps_its_findings() {
    assert_unchanged(
        "playwright_setup_failure_required_companion_imports",
        "test-cases/rules/required-companion-imports/prepared-shared",
        ".no-mistakes.yml",
    );
}

#[test]
fn executor_name_warnings_are_kept() {
    assert_unchanged(
        "playwright_setup_failure_executor_warnings",
        "fixtures/check/postgres-executor-names",
        "override.yml",
    );
}
