use super::check_json_snapshot::{assert_saved_fixture, rules_path};

const RULE: &str = "dependency-license-policy";

#[test]
fn dependency_license_policy_check_json_snapshot() {
    let main_root = rules_path(RULE, "fixture", "main");
    assert_saved_fixture(
        "dependency_license_policy",
        &[
            (
                "report",
                main_root.clone(),
                rules_path(RULE, "configs", "default.yml"),
            ),
            (
                "no_stale",
                main_root.clone(),
                rules_path(RULE, "configs", "no-stale.yml"),
            ),
            (
                "clean",
                rules_path(RULE, "fixture", "clean"),
                rules_path(RULE, "configs", "advise.yml"),
            ),
            (
                "custom",
                rules_path(RULE, "fixture", "custom"),
                rules_path(RULE, "configs", "custom.yml"),
            ),
            (
                "requirements",
                rules_path(RULE, "fixture", "requirements"),
                rules_path(RULE, "configs", "requirements.yml"),
            ),
            (
                "missing",
                main_root,
                rules_path(RULE, "configs", "missing.yml"),
            ),
            (
                "malformed_advise",
                rules_path(RULE, "fixture", "malformed"),
                rules_path(RULE, "configs", "advise.yml"),
            ),
            (
                "pnpm_error_advise",
                rules_path(RULE, "fixture", "pnpm-error"),
                rules_path(RULE, "configs", "advise.yml"),
            ),
        ],
    );
}

#[test]
fn dependency_license_policy_managers_check_json_snapshot() {
    let npm = rules_path(RULE, "configs", "npm-query.yml");
    let yarn = rules_path(RULE, "configs", "yarn-table.yml");
    let cdx = rules_path(RULE, "configs", "cyclonedx.yml");
    assert_saved_fixture(
        "dependency_license_policy_managers",
        &[
            (
                "npm_query_pass",
                rules_path(RULE, "fixture", "npm-query-pass"),
                npm.clone(),
            ),
            (
                "npm_query_fail",
                rules_path(RULE, "fixture", "npm-query-fail"),
                npm.clone(),
            ),
            (
                "npm_query_mixed_unknown_fail",
                rules_path(RULE, "fixture", "npm-query-mixed-unknown-fail"),
                npm,
            ),
            (
                "npm_query_error_advise",
                rules_path(RULE, "fixture", "npm-query-error-advise"),
                rules_path(RULE, "configs", "npm-query-advise.yml"),
            ),
            (
                "yarn_table_pass",
                rules_path(RULE, "fixture", "yarn-table-pass"),
                yarn.clone(),
            ),
            (
                "yarn_table_fail",
                rules_path(RULE, "fixture", "yarn-table-fail"),
                yarn.clone(),
            ),
            (
                "yarn_table_missing_name",
                rules_path(RULE, "fixture", "yarn-table-missing-name"),
                yarn,
            ),
            (
                "yarn_table_error_advise",
                rules_path(RULE, "fixture", "yarn-table-error-advise"),
                rules_path(RULE, "configs", "yarn-table-advise.yml"),
            ),
            (
                "cyclonedx_pass",
                rules_path(RULE, "fixture", "cyclonedx-pass"),
                cdx.clone(),
            ),
            (
                "cyclonedx_fail",
                rules_path(RULE, "fixture", "cyclonedx-fail"),
                cdx.clone(),
            ),
            (
                "cyclonedx_nested_fail",
                rules_path(RULE, "fixture", "cyclonedx-nested-fail"),
                cdx.clone(),
            ),
            (
                "cyclonedx_mixed_unknown_fail",
                rules_path(RULE, "fixture", "cyclonedx-mixed-unknown-fail"),
                cdx,
            ),
            (
                "cyclonedx_lockfile_advise",
                rules_path(RULE, "fixture", "cyclonedx-lockfile-advise"),
                rules_path(RULE, "configs", "cyclonedx-advise.yml"),
            ),
        ],
    );
}
