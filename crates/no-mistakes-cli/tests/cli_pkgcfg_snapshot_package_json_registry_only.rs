use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use std::path::PathBuf;

const RULE: &str = "package-json-registry-only";

fn fixture(name: &str) -> PathBuf {
    rules_path(RULE, "fixture", name)
}

fn config(name: &str) -> PathBuf {
    rules_path(RULE, "configs", name)
}

fn saved_root(base: &str, name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/rules")
            .join(base)
            .join(name),
    )
}

#[test]
fn package_json_registry_only_json_matches_snapshot() {
    let empty = config("empty.yml");
    let lockfile = config("lockfile.yml");
    assert_saved_fixture(
        "package_json_registry_only",
        &[
            ("all_dep_fields", fixture("all-dep-fields"), empty.clone()),
            ("finding_message", fixture("finding-message"), empty.clone()),
            ("pass", fixture("pass"), empty.clone()),
            ("fail", fixture("fail"), empty.clone()),
            (
                "bun_catalogs_pass",
                fixture("bun-catalogs-pass"),
                empty.clone(),
            ),
            ("bun_catalogs_fail", fixture("bun-catalogs-fail"), empty),
            (
                "lockfile_tarball",
                fixture("lockfile-tarball"),
                lockfile.clone(),
            ),
            (
                "lockfile_registry_tarball",
                fixture("lockfile-registry-tarball"),
                lockfile.clone(),
            ),
            (
                "lockfile_tarball_disable_line",
                fixture("lockfile-tarball-disable-line"),
                lockfile.clone(),
            ),
            (
                "lockfile_excluded",
                fixture("lockfile-tarball"),
                config("lockfile-exclude.yml"),
            ),
            (
                "lockfile_integrity",
                fixture("lockfile-integrity"),
                lockfile.clone(),
            ),
            (
                "lockfile_invalid_yaml",
                fixture("lockfile-invalid-yaml"),
                lockfile.clone(),
            ),
            (
                "lockfile_no_packages",
                fixture("lockfile-no-packages"),
                lockfile.clone(),
            ),
            (
                "lockfile_no_resolution",
                fixture("lockfile-no-resolution"),
                lockfile.clone(),
            ),
            ("scopes_a", fixture("scopes-filter"), config("scopes-a.yml")),
            (
                "missing_lockfile",
                fixture("missing-input"),
                config("missing-lockfile.yml"),
            ),
            (
                "broken_json",
                fixture("unanalyzable"),
                config("broken-include.yml"),
            ),
            (
                "both_projects_report",
                fixture("project-lockfile-scope"),
                config("both-report.yml"),
            ),
            (
                "both_projects_advise",
                fixture("project-lockfile-scope"),
                config("both-advise.yml"),
            ),
            (
                "both_projects_ignore",
                fixture("project-lockfile-scope"),
                config("both-ignore.yml"),
            ),
            (
                "web_only_report",
                fixture("project-lockfile-scope"),
                config("web-report.yml"),
            ),
            (
                "web_only_advise",
                fixture("project-lockfile-scope"),
                config("web-advise.yml"),
            ),
            (
                "web_only_ignore",
                fixture("project-lockfile-scope"),
                config("web-ignore.yml"),
            ),
            (
                "unused_admin_exclusion_without_lockfile_check",
                fixture("project-lockfile-scope"),
                config("no-lockfile-excluded.yml"),
            ),
            (
                "excluded_admin_report",
                fixture("project-lockfile-scope"),
                config("excluded-report.yml"),
            ),
            (
                "excluded_admin_advise",
                fixture("project-lockfile-scope"),
                config("excluded-advise.yml"),
            ),
            (
                "excluded_admin_ignore",
                fixture("project-lockfile-scope"),
                config("excluded-ignore.yml"),
            ),
            (
                "pnpm12_env_tarball",
                saved_root("package-json-registry-only", "pnpm12-env-tarball"),
                lockfile.clone(),
            ),
            (
                "pnpm12_duplicate_tarball",
                saved_root("package-json-registry-only", "pnpm12-duplicate-tarball"),
                lockfile.clone(),
            ),
            (
                "pnpm12_project_git",
                saved_root("package-json-registry-only", "pnpm12-project-git"),
                lockfile.clone(),
            ),
            (
                "issue_1035_exotic",
                saved_root("pnpm12-issue-1035", "exotic"),
                lockfile.clone(),
            ),
            (
                "issue_1035_malformed",
                saved_root("pnpm12-issue-1035", "malformed"),
                lockfile.clone(),
            ),
            (
                "issue_1035_non_env",
                saved_root("pnpm12-issue-1035", "non-env"),
                lockfile.clone(),
            ),
            (
                "issue_1035_two_doc",
                saved_root("pnpm12-issue-1035", "two-doc"),
                lockfile.clone(),
            ),
            (
                "issue_1035_single_doc",
                saved_root("pnpm12-issue-1035", "single-doc"),
                lockfile,
            ),
        ],
    );
}

#[test]
fn package_json_registry_only_managers_json_matches_snapshot() {
    let npm = config("npm-lockfile.yml");
    let yarn = config("yarn-lockfile.yml");
    let bun = config("bun-lockfile.yml");
    assert_saved_fixture(
        "package_json_registry_only_managers",
        &[
            ("npm_pass", fixture("npm-pass"), npm.clone()),
            (
                "npm_scoped_registry_pass",
                fixture("npm-scoped-registry-pass"),
                npm.clone(),
            ),
            ("npm_fail", fixture("npm-fail"), npm.clone()),
            ("npm_v1_fail", fixture("npm-v1-fail"), npm.clone()),
            ("npm_malformed", fixture("npm-malformed"), npm.clone()),
            (
                "npm_unsupported_version",
                fixture("npm-unsupported-version"),
                npm.clone(),
            ),
            (
                "npm_unresolvable_link",
                fixture("npm-unresolvable-link"),
                npm.clone(),
            ),
            (
                "npm_unrecognized_resolved",
                fixture("npm-unrecognized-resolved"),
                npm,
            ),
            ("yarn_berry_pass", fixture("yarn-berry-pass"), yarn.clone()),
            ("yarn_berry_fail", fixture("yarn-berry-fail"), yarn.clone()),
            (
                "yarn_classic_pass",
                fixture("yarn-classic-pass"),
                yarn.clone(),
            ),
            (
                "yarn_classic_fail",
                fixture("yarn-classic-fail"),
                yarn.clone(),
            ),
            ("yarn_malformed", fixture("yarn-malformed"), yarn.clone()),
            (
                "yarn_berry_unrecognized",
                fixture("yarn-berry-unrecognized"),
                yarn.clone(),
            ),
            (
                "yarn_classic_unrecognized",
                fixture("yarn-classic-unrecognized"),
                yarn,
            ),
            ("bun_pass", fixture("bun-pass"), bun.clone()),
            ("bun_fail", fixture("bun-fail"), bun.clone()),
            ("bun_malformed", fixture("bun-malformed"), bun.clone()),
            (
                "bun_unrecognized_specifier",
                fixture("bun-unrecognized-specifier"),
                bun,
            ),
            ("bun_lockb", fixture("bun-lockb"), config("bun-lockb.yml")),
            (
                "custom_format_override",
                fixture("custom-format-override"),
                config("custom-bun-format.yml"),
            ),
            (
                "unsupported_basename",
                fixture("unsupported-basename"),
                config("unsupported-basename.yml"),
            ),
        ],
    );
}
