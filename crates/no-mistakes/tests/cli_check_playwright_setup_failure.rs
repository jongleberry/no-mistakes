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
    assert_unchanged_with_prepare(name, tree, config, |_| {});
}

fn assert_unchanged_with_prepare(
    name: &str,
    tree: &str,
    config: &str,
    mut prepare: impl FnMut(&mut serde_json::Value),
) {
    let root = saved(tree);
    let report = check_json_snapshot::assert_saved_fixture_checked(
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
        false,
        &[],
        &mut prepare,
    );
    let without = &report["without-playwright"]["report"];
    let broken = &report["playwright-config-missing"]["report"];
    let mut expected = without.clone();
    let mut actual = broken.clone();
    if let Some(report) = expected.as_object_mut() {
        report.remove("incomplete");
    }
    if let Some(report) = actual.as_object_mut() {
        report.remove("incomplete");
    }
    assert_eq!(expected, actual, "{name}: report outside incomplete");
    assert!(
        broken["incomplete"]
            .as_array()
            .is_some_and(|entries| entries
                .iter()
                .any(|entry| entry["consumer"] == "playwright-coverage")),
        "{name}: the Playwright setup failure must still be reported"
    );
}

fn strip_missing_dotnet_incomplete(value: &mut serde_json::Value) {
    let Some(cases) = value.as_object_mut() else {
        return;
    };
    for case in cases.values_mut() {
        let Some(report) = case
            .get_mut("report")
            .and_then(serde_json::Value::as_object_mut)
        else {
            continue;
        };
        let empty = report
            .get_mut("incomplete")
            .and_then(serde_json::Value::as_array_mut)
            .is_some_and(|incomplete| {
                incomplete.retain(|entry| {
                    entry["consumer"] != "dotnet"
                        || !entry["message"].as_str().is_some_and(|message| {
                            message.starts_with("dotnet executable unavailable:")
                        })
                });
                incomplete.is_empty()
            });
        if empty {
            report.remove("incomplete");
        }
    }
}

#[test]
fn server_route_client_boundary_keeps_its_findings() {
    assert_unchanged_with_prepare(
        "playwright_setup_failure_server_route_client_boundary",
        "test-cases/rules/server-route-client-boundary/ordinary",
        "default.yml",
        strip_missing_dotnet_incomplete,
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

#[test]
fn vitest_default_excludes_keeps_its_lint_prerequisite() {
    assert_unchanged(
        "playwright_setup_failure_vitest_lint_prerequisite",
        "test-cases/rules/vitest-default-excludes/lint-prerequisite",
        "enforced.yml",
    );
}

#[test]
fn disable_comment_audit_keeps_its_rule_scope() {
    assert_unchanged(
        "playwright_setup_failure_disable_comment_audit",
        "test-cases/rules/vitest-default-excludes/disable-directive-prerequisite",
        "enforced.yml",
    );
}

#[test]
fn postgres_unparseable_statement_is_not_duplicated() {
    assert_unchanged(
        "playwright_setup_failure_postgres_unparseable",
        "test-cases/rules/postgres-ddl-unanalyzable/fixture/partial-mode",
        "enforced.yml",
    );
}
