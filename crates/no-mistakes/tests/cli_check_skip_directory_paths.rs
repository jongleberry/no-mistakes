use super::check_json_snapshot::assert_saved_fixture;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/check-discovery")
            .join(name)
            .join("fixture"),
    )
}

fn cases(root: &Path, names: &[&'static str]) -> Vec<(&'static str, PathBuf, PathBuf)> {
    names
        .iter()
        .map(|name| (*name, root.to_path_buf(), root.join(format!("{name}.yml"))))
        .collect()
}

const PATH_ENTRY_CASES: &[&str] = &[
    ".no-mistakes",
    "filesystem-include",
    "filesystem-project-root",
    "globstar-at",
    "globstar-below",
    "names",
    "nested-project",
    "own-include-by-name",
    "own-include-by-path",
    "project-at-name",
    "project-at-path",
    "reopen-by-name",
    "reopen-by-name-slash",
    "reopen-by-path",
    "trailing-slash",
];

#[test]
fn skip_directory_path_entries_apply_in_check() {
    let root = fixture("skip-directory-path-entries");
    assert_saved_fixture(
        "check_skip_directory_path_entries",
        &cases(&root, PATH_ENTRY_CASES),
    );
}

#[test]
fn skip_directory_path_entries_apply_in_check_without_git() {
    // A copy outside a repository takes the walk that does not ask Git.
    let copy = super::saved_fixture::materialize_path(&fixture("skip-directory-path-entries"));
    let root = no_mistakes::codebase::ts_resolver::normalize_path(copy.path());
    assert_saved_fixture(
        "check_skip_directory_path_entries_without_git",
        &cases(&root, PATH_ENTRY_CASES),
    );
}

#[test]
fn unique_exports_own_include_reopens_a_skipped_folder() {
    let root = fixture("skip-directory-own-include");
    assert_saved_fixture(
        "check_skip_directory_own_include",
        &cases(&root, &[".no-mistakes", "by-name", "other-rule-include"]),
    );
}

#[test]
fn dynamic_import_reachability_applies_nested_skip_names() {
    let root = fixture("skip-directory-dynamic-imports");
    assert_saved_fixture(
        "check_skip_directory_dynamic_imports",
        &cases(
            &root,
            &[
                ".no-mistakes",
                "other-include",
                "own-include",
                "project-root",
                "project-root-reopened",
            ],
        ),
    );
}
