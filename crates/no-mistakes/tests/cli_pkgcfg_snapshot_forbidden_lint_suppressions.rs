use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use std::path::PathBuf;

fn cfg(name: &str) -> PathBuf {
    rules_path("forbidden-lint-suppressions", "configs", name)
}

#[test]
fn forbidden_lint_suppressions_json_matches_snapshot() {
    let root = rules_path("forbidden-lint-suppressions", "fixture", ".");
    assert_saved_fixture(
        "forbidden_lint_suppressions",
        &[
            ("default", root.clone(), cfg("default.yml")),
            ("explicit", root.clone(), cfg("explicit.yml")),
            ("blanket", root.clone(), cfg("blanket.yml")),
            ("typescript", root.clone(), cfg("ts.yml")),
            ("no_directives", root.clone(), cfg("none.yml")),
            ("no_matches", root.clone(), cfg("no-matches.yml")),
            ("excluded", root.clone(), cfg("excluded.yml")),
            ("custom_message", root.clone(), cfg("custom.yml")),
            ("quoted", root.clone(), cfg("quoted.yml")),
            ("html_comments", root, cfg("html.yml")),
        ],
    );
}

#[test]
fn included_comments_json_matches_snapshot() {
    let root = rules_path("forbidden-lint-suppressions", "included", ".");
    assert_saved_fixture(
        "included_comments",
        &[
            ("explicit", root.clone(), root.join(".no-mistakes.yml")),
            ("project", root.clone(), root.join("project.yml")),
        ],
    );
}

#[test]
fn registry_literals_json_matches_snapshot() {
    let root = rules_path("finite-set-consistency", "registry", ".");
    assert_saved_fixture(
        "registry_literals",
        &[
            (
                "missing_and_stale",
                root.clone(),
                root.join(".no-mistakes.yml"),
            ),
            ("complete", root.clone(), root.join("pass.yml")),
            ("supplemental", root.clone(), root.join("supplemental.yml")),
            ("unsupported", root.clone(), root.join("computed.yml")),
            (
                "unsupported_types",
                root.clone(),
                root.join("unsupported.yml"),
            ),
            ("advisory", root.clone(), root.join("advise.yml")),
            ("missing_target", root.clone(), root.join("missing.yml")),
        ],
    );
}
