use crate::playwright::selectors::{
    collect_app_selectors, compile_selector_regexes,
    extract_app_selectors_with_regexes_from_visible, AppSelector,
};
use crate::playwright::test_support::fixture_path;
use std::collections::BTreeMap;

fn attrs() -> Vec<String> {
    vec!["data-testid".to_string(), "data-pw".to_string()]
}

#[test]
fn pass4b_selector_import_skips_ignored_candidate_for_visible_fallback() {
    let fixture = crate::test_support::materialize_gitignore_fixture("pass4b-shadow");
    crate::test_support::git_init(fixture.path());
    crate::test_support::git_add_all(fixture.path());
    let root = crate::codebase::ts_resolver::normalize_path(fixture.path());
    let app = root.join("playwright/App.tsx");
    let source = std::fs::read_to_string(&app).unwrap();
    let visible = crate::codebase::ts_source::discover_visible_paths(&root)
        .into_iter()
        .map(|path| crate::codebase::ts_resolver::normalize_path(&path))
        .collect::<crate::fx::PathSet>();
    let regexes = compile_selector_regexes(&["data-testid".to_string()], &BTreeMap::new());

    let selectors =
        extract_app_selectors_with_regexes_from_visible(&app, &source, &regexes, &visible, None)
            .unwrap();

    assert_eq!(selectors.len(), 1);
    assert_eq!(selectors[0].display_value(), "visible-selector");

    let discovered =
        collect_app_selectors(&root.join("playwright"), &["data-testid".to_string()]).unwrap();
    assert_eq!(discovered.len(), 1);
    assert_eq!(discovered[0].display_value(), "visible-selector");
}

#[test]
fn collect_app_selectors_reads_source_files_and_skips_build_dirs() {
    let root = fixture_path(&["ast-snippets", "selectors", "collect-app"]);
    let selectors = collect_app_selectors(&root, &attrs()).unwrap();
    assert_eq!(selectors.len(), 1);
    assert_eq!(selectors[0].display_value(), "ok");
    assert!(collect_app_selectors(&root.join("missing"), &attrs())
        .unwrap()
        .is_empty());
    let invalid = fixture_path(&[
        "ast-snippets",
        "main",
        "invalid-selector-source",
        "web",
        "app",
    ]);
    assert!(collect_app_selectors(&invalid, &attrs()).is_err());
}

#[test]
#[cfg(unix)]
fn collect_app_selectors_reads_symlinked_source_files() {
    let temp = tempfile::tempdir().unwrap();
    let source = fixture_path(&["ast-snippets", "selectors", "collect-app", "page.tsx"]);
    let link = temp.path().join("linked.tsx");
    std::os::unix::fs::symlink(source, &link).unwrap();

    let selectors = collect_app_selectors(temp.path(), &attrs()).unwrap();
    assert_eq!(selectors.len(), 1);
    assert_eq!(selectors[0].file, link);
    assert_eq!(selectors[0].display_value(), "ok");
}

#[test]
fn collect_app_selectors_handles_all_file_and_dir_types() {
    let source = fixture_path(&["ast-snippets", "collect-app-file-types"]);
    let temp = crate::test_support::materialize_saved_fixture(&source);
    let root = temp.path();
    // A committed path cannot contain a `.git` directory. The skip is the
    // behavior under test, so create that directory in the temp copy only.
    std::fs::create_dir(root.join(".git")).unwrap();
    std::fs::copy(
        root.join("node_modules/ignored.tsx"),
        root.join(".git/ignored.tsx"),
    )
    .unwrap();
    let selectors = collect_app_selectors(root, &attrs()).unwrap();
    let mut values: Vec<String> = selectors.iter().map(AppSelector::display_value).collect();
    values.sort();
    assert_eq!(values, vec!["valid"]);
}

#[test]
#[cfg(unix)]
fn collect_app_selectors_handles_unreadable_files() {
    let source = fixture_path(&["ast-snippets", "collect-app-unreadable"]);
    let root = crate::test_support::materialize_saved_fixture(&source);
    let file_path = root.path().join("unreadable.tsx");

    use std::os::unix::fs::PermissionsExt;
    let mut perms = std::fs::metadata(&file_path).unwrap().permissions();
    perms.set_mode(0o000);
    std::fs::set_permissions(&file_path, perms).unwrap();

    assert!(collect_app_selectors(root.path(), &attrs()).is_err());
}

#[test]
fn collect_app_selectors_handles_missing_root() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("missing");
    let selectors = collect_app_selectors(&root, &attrs()).unwrap();
    assert!(selectors.is_empty());
}
