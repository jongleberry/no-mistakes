use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use std::path::PathBuf;

const RULE: &str = "pnpm-release-age-policy";

fn case(
    label: &'static str,
    scenario: &'static str,
    config: &'static str,
) -> (&'static str, PathBuf, PathBuf) {
    (
        label,
        rules_path(RULE, "fixture", scenario),
        rules_path(RULE, "configs", config),
    )
}

fn saved_case(
    label: &'static str,
    root: &str,
    name: &'static str,
    config: &'static str,
) -> (&'static str, PathBuf, PathBuf) {
    (
        label,
        no_mistakes::codebase::ts_resolver::normalize_path(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/rules")
                .join(root)
                .join(name),
        ),
        rules_path(RULE, "configs", config),
    )
}

#[test]
fn pnpm_release_age_policy_json_matches_snapshot() {
    let cases = vec![
        case("pass", "pass", "registered.yml"),
        case("fail_exclude", "fail-exclude", "registered.yml"),
        case("fail_dependabot", "fail-dependabot", "registered.yml"),
        case(
            "dependabot_directories_fail",
            "dependabot-directories-fail",
            "registered.yml",
        ),
        case(
            "dependabot_directories_pass",
            "dependabot-directories-pass",
            "registered.yml",
        ),
        case(
            "dependabot_recursive_fail",
            "dependabot-recursive-fail",
            "registered.yml",
        ),
        case(
            "dependabot_recursive_pass",
            "dependabot-recursive-pass",
            "registered.yml",
        ),
        case(
            "dependabot_star_fail",
            "dependabot-star-fail",
            "registered.yml",
        ),
        case(
            "dependabot_star_pass",
            "dependabot-star-pass",
            "registered.yml",
        ),
        case(
            "dependabot_nonroot_pass",
            "dependabot-nonroot-pass",
            "registered.yml",
        ),
        case(
            "dependabot_singular_glob_pass",
            "dependabot-singular-glob-pass",
            "registered.yml",
        ),
        case(
            "dependabot_yaml_fail",
            "dependabot-yaml-fail",
            "registered.yml",
        ),
        case(
            "dependabot_yaml_pass",
            "dependabot-yaml-pass",
            "registered.yml",
        ),
        case(
            "dependabot_pr_limit_zero_pass",
            "dependabot-pr-limit-zero-pass",
            "registered.yml",
        ),
        case(
            "dependabot_default_days_zero_pass",
            "dependabot-default-days-zero-pass",
            "registered.yml",
        ),
        case(
            "dependabot_default_days_zero_major_fail",
            "dependabot-default-days-zero-major-fail",
            "registered.yml",
        ),
        case(
            "dependabot_include_pass",
            "dependabot-include-pass",
            "registered.yml",
        ),
        case(
            "dependabot_include_fail",
            "dependabot-include-fail",
            "registered.yml",
        ),
        case(
            "dependabot_include_empty_fail",
            "dependabot-include-empty-fail",
            "registered.yml",
        ),
        case(
            "dependabot_multiple_fail",
            "dependabot-multiple-fail",
            "registered.yml",
        ),
        case(
            "dependabot_multiple_pass",
            "dependabot-multiple-pass",
            "registered.yml",
        ),
        case(
            "dependabot_merge_pass",
            "dependabot-merge-pass",
            "registered.yml",
        ),
        case(
            "dependabot_both_extensions_pass",
            "dependabot-both-extensions-pass",
            "registered.yml",
        ),
        case(
            "dependabot_explicit_path_pass",
            "dependabot-explicit-path-pass",
            "registered-dependabot-custom-path.yml",
        ),
        case("fail_lockfile", "fail-lockfile", "registered.yml"),
        case("fail_graph", "fail-graph", "registered.yml"),
        case("empty_options", "fail-exclude", "empty.yml"),
        case("scoped_prefixes_only", "scoped-only", "scoped-only.yml"),
        case(
            "scoped_prefixes_only_pass",
            "scoped-only-pass",
            "scoped-only.yml",
        ),
        case(
            "local_dependencies",
            "local-dependencies",
            "scoped-registered.yml",
        ),
        case(
            "malformed_workspace",
            "malformed-workspace",
            "registered.yml",
        ),
        case(
            "invalid_workspace_yaml",
            "invalid-workspace-yaml",
            "registered.yml",
        ),
        case("non_mapping", "non-mapping-workspace", "registered.yml"),
        case("non_mapping_scan", "non-mapping-scan", "registered.yml"),
        case("grouped_pass", "pass", "grouped.yml"),
        case("invalid_groups", "pass", "invalid-groups.yml"),
        case("duplicate_selectors", "pass", "duplicate-selectors.yml"),
        case("past_eligibility", "pass", "past-eligibility.yml"),
        case("included_exclude", "included-exclude", "registered.yml"),
        case("duplicate_exclude", "duplicate-exclude", "registered.yml"),
        case("disable_file", "disable-file", "registered.yml"),
        case("unreadable_exclude", "unreadable-exclude", "registered.yml"),
        // The unit file list always named dependabot.yml, even when absent.
        saved_case(
            "pnpm12_project",
            "pnpm-release-age-policy",
            "pnpm12-project-package",
            "registered-dependabot-path.yml",
        ),
        saved_case(
            "pnpm12_env",
            "pnpm-release-age-policy",
            "pnpm12-env-package",
            "registered-dependabot-path.yml",
        ),
        saved_case(
            "pnpm12_absent",
            "pnpm-release-age-policy",
            "pnpm12-absent-project",
            "registered-dependabot-path.yml",
        ),
        saved_case(
            "issue_two_doc",
            "pnpm12-issue-1035",
            "two-doc",
            "issue-1035.yml",
        ),
        saved_case(
            "issue_single_doc",
            "pnpm12-issue-1035",
            "single-doc",
            "issue-1035.yml",
        ),
        saved_case(
            "issue_malformed",
            "pnpm12-issue-1035",
            "malformed",
            "issue-1035.yml",
        ),
        saved_case(
            "issue_non_env",
            "pnpm12-issue-1035",
            "non-env",
            "issue-1035.yml",
        ),
        saved_case(
            "issue_missing_lock",
            "pnpm12-issue-1035",
            "two-doc",
            "issue-missing-lock.yml",
        ),
    ];
    assert_saved_fixture("pnpm_release_age_policy", &cases);
}

#[test]
fn pnpm_release_age_policy_globs_match_snapshot() {
    let cases = [
        case("pass", "glob-pass", "registered-glob.yml"),
        case("unmatched", "glob-unmatched", "registered-glob.yml"),
        case("overbroad", "glob-overbroad", "registered-glob.yml"),
        case("mixed", "glob-mixed", "registered-mixed-glob.yml"),
        case(
            "dependabot_mismatch",
            "glob-dependabot-mismatch",
            "registered-glob.yml",
        ),
        case("invalid_registry", "glob-pass", "invalid-glob.yml"),
        case("incomplete", "glob-incomplete", "registered-glob.yml"),
        case(
            "incomplete_ignored",
            "glob-incomplete",
            "registered-glob-ignore.yml",
        ),
    ];
    assert_saved_fixture("pnpm_release_age_policy_globs", &cases);
}

#[test]
fn pnpm_release_age_policy_bunfig_matches_snapshot() {
    let cases = [
        case("pass_duration", "bunfig-pass", "bunfig-registered.yml"),
        case(
            "pass_seconds",
            "bunfig-seconds-pass",
            "bunfig-registered.yml",
        ),
        case("fail", "bunfig-fail", "bunfig-registered.yml"),
        case(
            "local_dependencies",
            "bunfig-local-dependencies",
            "bunfig-scoped-only.yml",
        ),
        case(
            "nested_local_dependencies",
            "bunfig-nested-local-dependencies",
            "bunfig-nested-scoped-only.yml",
        ),
        case(
            "root_catalog_fallback",
            "bunfig-root-catalog-fallback",
            "bunfig-tools-scoped-only.yml",
        ),
        case(
            "catalog_by_manifest",
            "bunfig-catalog-by-manifest",
            "bunfig-tools-scoped-only.yml",
        ),
        case(
            "invalid_toml",
            "bunfig-invalid-toml",
            "bunfig-registered.yml",
        ),
    ];
    assert_saved_fixture("pnpm_release_age_policy_bunfig", &cases);
}
