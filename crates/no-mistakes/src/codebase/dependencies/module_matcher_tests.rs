use super::*;

#[test]
fn empty_patterns_return_none() {
    assert!(ModuleGlobMatcher::new(&[]).unwrap().is_none());
}

#[test]
fn invalid_glob_pattern_returns_error() {
    assert!(ModuleGlobMatcher::new(&["[invalid".to_string()]).is_err());
}

#[test]
fn nuget_edges_match_case_insensitively_without_affecting_other_ecosystems() {
    let matcher = ModuleGlobMatcher::new(&["legacy.json".to_string(), "OLD.*".to_string()])
        .unwrap()
        .unwrap();

    assert_eq!(
        matcher.matched_via("Legacy.Json", &[EdgeKind::DotnetProjectDependency]),
        Some(vec![EdgeKind::DotnetProjectDependency])
    );
    assert_eq!(
        matcher.matched_via("old.helpers", &[EdgeKind::DotnetProjectDependency]),
        Some(vec![EdgeKind::DotnetProjectDependency])
    );
    assert_eq!(
        matcher.matched_via("Legacy.Json", &[EdgeKind::Import]),
        None
    );
    assert_eq!(
        matcher.matched_via("Legacy.Json", &[EdgeKind::PackageDependency]),
        None
    );
}

#[test]
fn exact_match_preserves_all_via_kinds_while_folded_match_keeps_only_dotnet() {
    let matcher = ModuleGlobMatcher::new(&["legacy.json".to_string()])
        .unwrap()
        .unwrap();

    assert_eq!(
        matcher.matched_via(
            "legacy.json",
            &[EdgeKind::Import, EdgeKind::DotnetProjectDependency]
        ),
        Some(vec![EdgeKind::Import, EdgeKind::DotnetProjectDependency])
    );
    assert_eq!(
        matcher.matched_via(
            "Legacy.Json",
            &[EdgeKind::Import, EdgeKind::DotnetProjectDependency]
        ),
        Some(vec![EdgeKind::DotnetProjectDependency])
    );
}

#[test]
fn default_matcher_keeps_node_builtin_spellings_distinct_for_dependency_queries() {
    let bare = ModuleGlobMatcher::new(&["child_process".to_string()])
        .unwrap()
        .unwrap();
    assert_eq!(
        bare.matched_via("child_process", &[EdgeKind::Import]),
        Some(vec![EdgeKind::Import])
    );
    assert_eq!(
        bare.matched_via("node:child_process", &[EdgeKind::Import]),
        None
    );

    let prefixed =
        ModuleGlobMatcher::new(&["node:child_process".to_string(), "node:*".to_string()])
            .unwrap()
            .unwrap();
    assert_eq!(
        prefixed.matched_via("child_process", &[EdgeKind::Import]),
        None
    );
}

#[test]
fn node_builtins_match_bidirectionally_on_js_imports_without_treating_packages_as_builtins() {
    let bare = ModuleGlobMatcher::new_with_node_builtin_aliases(&[
        "child_process".to_string(),
        "fs/*".to_string(),
    ])
    .unwrap()
    .unwrap();
    assert_eq!(
        bare.matched_via("node:child_process", &[EdgeKind::Import]),
        Some(vec![EdgeKind::Import])
    );
    assert_eq!(
        bare.matched_via(
            "node:fs/promises",
            &[EdgeKind::TypeImport, EdgeKind::Require]
        ),
        Some(vec![EdgeKind::TypeImport, EdgeKind::Require])
    );
    assert_eq!(bare.matched_via("node:path", &[EdgeKind::Import]), None);

    let prefixed = ModuleGlobMatcher::new_with_node_builtin_aliases(&[
        "node:child_process".to_string(),
        "node:*".to_string(),
    ])
    .unwrap()
    .unwrap();
    assert_eq!(
        prefixed.matched_via(
            "child_process",
            &[EdgeKind::Import, EdgeKind::PackageDependency]
        ),
        Some(vec![EdgeKind::Import])
    );
    assert_eq!(
        prefixed.matched_via("events", &[EdgeKind::PackageDependency]),
        None
    );
    assert_eq!(prefixed.matched_via("test", &[EdgeKind::Import]), None);
    assert_eq!(
        prefixed.matched_via("test/reporters", &[EdgeKind::Import]),
        None
    );
    assert_eq!(
        prefixed.matched_via("process/browser", &[EdgeKind::Import]),
        None
    );
    assert_eq!(prefixed.matched_via("punycode/", &[EdgeKind::Import]), None);
    assert_eq!(
        prefixed.matched_via("util/types", &[EdgeKind::Import]),
        Some(vec![EdgeKind::Import])
    );
    assert_eq!(prefixed.matched_via("sharp", &[EdgeKind::Import]), None);

    let pkg_test = ModuleGlobMatcher::new_with_node_builtin_aliases(&[
        "test".to_string(),
        "test/reporters".to_string(),
        "process/browser".to_string(),
        "punycode/".to_string(),
        "sharp".to_string(),
    ])
    .unwrap()
    .unwrap();
    assert_eq!(pkg_test.matched_via("node:test", &[EdgeKind::Import]), None);
    assert_eq!(
        pkg_test.matched_via("node:test/reporters", &[EdgeKind::Import]),
        None
    );
    assert_eq!(
        pkg_test.matched_via("node:process/browser", &[EdgeKind::Import]),
        None
    );
    assert_eq!(
        pkg_test.matched_via("node:punycode/", &[EdgeKind::Import]),
        None
    );
    assert_eq!(
        pkg_test.matched_via("node:sharp", &[EdgeKind::Import]),
        None
    );
}
