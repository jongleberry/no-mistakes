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
                "legacy_stale",
                main_root.clone(),
                rules_path(RULE, "configs", "legacy-stale.yml"),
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
