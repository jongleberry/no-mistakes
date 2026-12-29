use super::check_json_snapshot::{
    assert_saved_fixture, assert_saved_fixture_with_env_and_args, rules_path,
};

const RULE: &str = "package-json-no-exact-versions";

#[test]
fn package_json_no_exact_versions_json_matches_snapshot() {
    let empty = rules_path(RULE, "configs", "empty.yml");
    assert_saved_fixture(
        "package_json_no_exact_versions",
        &[
            ("fail", rules_path(RULE, "fixture", "fail"), empty.clone()),
            ("pass", rules_path(RULE, "fixture", "pass"), empty.clone()),
            (
                "exceptions",
                rules_path(RULE, "fixture", "exceptions"),
                rules_path(RULE, "configs", "exceptions.yml"),
            ),
            (
                "exception_scope",
                rules_path(RULE, "fixture", "exception-scope"),
                rules_path(RULE, "configs", "exceptions.yml"),
            ),
            (
                "unanalyzable",
                rules_path(RULE, "fixture", "unanalyzable"),
                empty,
            ),
        ],
    );
}

#[test]
fn package_json_no_exact_versions_named_file_requires_full_check_snapshot() {
    let empty = rules_path(RULE, "configs", "empty.yml");
    assert_saved_fixture_with_env_and_args(
        "package_json_no_exact_versions_named_file_requires_full_check",
        &[
            ("fail", rules_path(RULE, "fixture", "fail"), empty.clone()),
            ("pass", rules_path(RULE, "fixture", "pass"), empty),
        ],
        &[],
        &["--files", "src/index.ts"],
    );
}
