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
