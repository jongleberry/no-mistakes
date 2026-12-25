use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use std::path::PathBuf;

const RULE: &str = "package-json-nested-workspace-coverage";

fn root(name: &str) -> PathBuf {
    rules_path(RULE, name, ".")
}

fn config(name: &str) -> PathBuf {
    rules_path(RULE, "configs", name)
}

#[test]
fn package_json_nested_workspace_coverage_json_matches_snapshot() {
    let shared = config("shared.yml");
    assert_saved_fixture(
        "package_json_nested_workspace_coverage",
        &[
            ("valid", root("valid"), shared.clone()),
            ("parent_path", root("parent-path"), shared.clone()),
            (
                "sibling_prefix",
                root("sibling-prefix"),
                config("sibling-prefix.yml"),
            ),
            ("extra", root("extra"), shared.clone()),
            ("missing", root("missing"), shared.clone()),
            ("object_form", root("object-form"), shared.clone()),
            (
                "object_form_reported",
                root("object-form-reported"),
                shared.clone(),
            ),
            ("glob", root("glob"), shared.clone()),
            ("brace_glob", root("brace-glob"), shared.clone()),
            ("lambda", root("lambda"), shared.clone()),
            ("partial", root("partial"), config("partial.yml")),
            ("unresolved", root("unresolved"), shared.clone()),
            (
                "excluded_broken_root",
                root("excluded-broken-root"),
                config("excluded-broken-root.yml"),
            ),
            (
                "broken_root",
                root("excluded-broken-root"),
                config("broken-root.yml"),
            ),
            ("empty_roots", root("valid"), config("empty-roots.yml")),
            (
                "empty_prefixes",
                root("valid"),
                config("empty-prefixes.yml"),
            ),
        ],
    );
}

/// The filters choose which roots are reported. `reports` and `money`, which
/// `include` leaves out, still show what `admin` depends on.
#[test]
fn package_json_nested_workspace_coverage_filters_json_matches_snapshot() {
    let cases = [
        "none",
        "exclude",
        "include",
        "two-entries",
        "project",
        "project-exclude",
    ]
    .map(|name| {
        (
            name,
            root("filters"),
            config(&format!("filters-{name}.yml")),
        )
    });
    assert_saved_fixture("package_json_nested_workspace_coverage_filters", &cases);
}

/// `portal` cannot be parsed. It is reported while its root is, also when
/// `include` names only the root, and `exclude` leaves it out.
#[test]
fn package_json_nested_workspace_coverage_unparsed_filters_json_matches_snapshot() {
    let cases = ["include", "exclude-child", "exclude", "project-exclude"].map(|name| {
        (
            name,
            root("filters-unparsed"),
            config(&format!("filters-{name}.yml")),
        )
    });
    assert_saved_fixture(
        "package_json_nested_workspace_coverage_unparsed_filters",
        &cases,
    );
}
