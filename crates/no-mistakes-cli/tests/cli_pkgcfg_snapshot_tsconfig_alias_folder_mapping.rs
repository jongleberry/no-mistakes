use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use std::path::PathBuf;

const RULE: &str = "tsconfig-alias-folder-mapping";

fn fixture(name: &str) -> PathBuf {
    rules_path(RULE, "fixture", name)
}

fn config(name: &str) -> PathBuf {
    rules_path(RULE, "configs", name)
}

#[test]
fn tsconfig_alias_folder_mapping_json_matches_snapshot() {
    // Former check / check_with_files output. Two cases stay in the unit tests:
    // a nonexistent tsconfig paired with include `[` (config load rejects the
    // glob first), and extends-missing (the CLI exits 2 with no JSON when the
    // extended file is absent).
    let agents = config("agents.yml");
    let locations = fixture("locations");
    assert_saved_fixture(
        "tsconfig_alias_folder_mapping",
        &[
            ("directory_mappings_pass", fixture("pass"), agents.clone()),
            ("valid_files", fixture("valid-files"), agents.clone()),
            ("wrong_files", fixture("wrong-files"), agents.clone()),
            ("fail", fixture("fail"), agents.clone()),
            ("no_options", fixture("fail"), config("empty-options.yml")),
            (
                "multiple_targets",
                fixture("multiple-targets"),
                agents.clone(),
            ),
            ("no_paths", fixture("no-paths"), agents.clone()),
            ("wrong_prefix", fixture("wrong-prefix"), agents.clone()),
            (
                "two_mappings",
                fixture("two-mappings"),
                config("two-mappings.yml"),
            ),
            (
                "exists_pass",
                fixture("exists-pass"),
                config("check-exists.yml"),
            ),
            (
                "exists_fail",
                fixture("exists-fail"),
                config("check-exists.yml"),
            ),
            (
                "disable_file",
                fixture("disable-file"),
                config("check-exists.yml"),
            ),
            (
                "disable_file_with_control",
                fixture("disable-file-with-control"),
                config("disable-file-with-control.yml"),
            ),
            (
                "disable_line",
                fixture("disable-line"),
                config("check-exists.yml"),
            ),
            (
                "disable_next_line",
                fixture("entry-suppression"),
                fixture("entry-suppression").join(".no-mistakes.yml"),
            ),
            (
                "exists_shape_without_check",
                fixture("exists-fail"),
                agents.clone(),
            ),
            (
                "resolved_targets",
                fixture("resolved-targets"),
                fixture("resolved-targets").join(".no-mistakes.yml"),
            ),
            (
                "misresolved_targets",
                fixture("misresolved-targets"),
                fixture("misresolved-targets").join(".no-mistakes.yml"),
            ),
            (
                "nested_base_dir",
                fixture("nested-base-dir"),
                fixture("nested-base-dir").join(".no-mistakes.yml"),
            ),
            (
                "nested_base_dir_fixed",
                fixture("nested-base-dir"),
                config("nested-base-dir-fixed.yml"),
            ),
            (
                "empty_base",
                fixture("empty-base"),
                config("empty-base.yml"),
            ),
            (
                "shared_root",
                fixture("shared-root"),
                config("shared-root.yml"),
            ),
            (
                "valid_files_second_mapping",
                fixture("valid-files"),
                config("agents-and-other.yml"),
            ),
            (
                "package_aliases",
                fixture("package-aliases"),
                agents.clone(),
            ),
            (
                "package_aliases_pass",
                fixture("package-aliases-pass"),
                agents.clone(),
            ),
            ("package_linked", fixture("package-linked"), agents.clone()),
            (
                "package_missing",
                fixture("package-missing"),
                agents.clone(),
            ),
            (
                "package_missing_own_paths",
                fixture("package-missing-own-paths"),
                agents.clone(),
            ),
            (
                "package_without_paths",
                fixture("package-without-paths"),
                agents.clone(),
            ),
            (
                "package_unreadable",
                fixture("package-unreadable"),
                agents.clone(),
            ),
            // The policy moves a package that was not read, in both states, and
            // leaves a proven mismatch a finding.
            (
                "package_missing_advise",
                fixture("package-missing"),
                config("agents-advise.yml"),
            ),
            (
                "package_missing_ignore",
                fixture("package-missing"),
                config("agents-ignore.yml"),
            ),
            (
                "package_unreadable_advise",
                fixture("package-unreadable"),
                config("agents-advise.yml"),
            ),
            (
                "package_unreadable_ignore",
                fixture("package-unreadable"),
                config("agents-ignore.yml"),
            ),
            (
                "config_dir_extends",
                fixture("config-dir-extends"),
                agents.clone(),
            ),
            (
                "config_dir_extends_advise",
                fixture("config-dir-extends"),
                config("agents-advise.yml"),
            ),
            (
                "config_dir_extends_ignore",
                fixture("config-dir-extends"),
                config("agents-ignore.yml"),
            ),
            (
                "config_dir_extends_with_paths",
                fixture("config-dir-extends-with-paths"),
                agents.clone(),
            ),
            ("fail_ignore", fixture("fail"), config("agents-ignore.yml")),
            (
                "package_dotted_name",
                fixture("package-dotted-name"),
                agents.clone(),
            ),
            (
                "package_exports",
                fixture("package-exports"),
                agents.clone(),
            ),
            (
                "package_subpath_outside_node_modules",
                fixture("package-subpath-outside-node-modules"),
                agents.clone(),
            ),
            ("locations", locations.clone(), agents),
            (
                "locations_empty_paths",
                locations.clone(),
                config("tsconfig-empty.yml"),
            ),
            (
                "locations_array_empty",
                locations.clone(),
                config("tsconfig-array-empty.yml"),
            ),
            (
                "locations_child",
                locations.clone(),
                config("tsconfig-child.yml"),
            ),
            (
                "locations_include_tsconfig",
                locations.clone(),
                config("include-tsconfig.yml"),
            ),
            (
                "locations_include_config",
                locations.clone(),
                config("include-config-json.yml"),
            ),
            (
                "locations_exclude_tsconfig",
                locations,
                config("exclude-tsconfig.yml"),
            ),
        ],
    );
}
