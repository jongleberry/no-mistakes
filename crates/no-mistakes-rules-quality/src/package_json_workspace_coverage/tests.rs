use super::patterns::{
    build_workspace_globset, normalize_relative_path, package_root_matches,
    unmatched_package_roots, unmatched_patterns,
};
#[test]
fn workspace_globset_builder_splits_includes_and_excludes() {
    let patterns = vec![
        "./packages/*".to_string(),
        "!./packages/internal".to_string(),
    ];
    let include = build_workspace_globset(&patterns, false).unwrap();
    let exclude = build_workspace_globset(&patterns, true).unwrap();

    assert!(include.is_match("packages/web"));
    assert!(include.is_match("packages/internal"));
    assert!(!include.is_match("packages/group/app"));
    assert!(exclude.is_match("packages/internal"));
    assert!(!exclude.is_match("packages/web"));
    assert!(build_workspace_globset(&["[".to_string()], false).is_err());
    assert_eq!(
        normalize_relative_path("./packages/../packages/web"),
        "packages/web"
    );
    assert_eq!(
        normalize_relative_path("*/../packages/*"),
        "*/../packages/*"
    );
}

#[test]
fn positive_patterns_match_alone_and_invalid_globs_fail() {
    let missing = unmatched_patterns(
        &[
            "packages/*".to_string(),
            "apps/*".to_string(),
            "!packages/hidden".to_string(),
        ],
        &["packages/hidden".to_string()],
    )
    .unwrap();
    assert_eq!(missing, vec!["apps/*".to_string()]);
    assert!(unmatched_patterns(&["[".to_string()], &[]).is_err());
}
fn fixture_root(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/package-json-workspace-coverage")
        .join(name)
}

fn package_name(path: &std::path::Path) -> Option<String> {
    let bytes = std::fs::read(path).unwrap();
    let json = serde_json::from_slice(&bytes).ok();
    super::package_name(json.as_ref())
}

#[test]
fn unnamed_manifest_package_name_is_absent() {
    let root = fixture_root("missing");
    assert_eq!(
        package_name(&root.join("packages/unnamed/package.json")),
        None
    );
}

#[test]
fn malformed_json_package_name_is_absent() {
    let root = fixture_root("invalid-package-json");
    assert_eq!(package_name(&root.join("packages/bad/package.json")), None);
}

#[test]
fn unmatched_package_roots_rejects_missing_empty_and_prefix_collisions() {
    assert!(package_root_matches("packages/api", "packages"));
    assert!(package_root_matches("services", "services"));
    assert!(!package_root_matches("packages-extra/api", "packages"));
    assert!(!package_root_matches("", ""));
    let missing = unmatched_package_roots(
        &[
            "./packages/".to_string(),
            "services".to_string(),
            "apps".to_string(),
            "apps".to_string(),
            ".".to_string(),
        ],
        &[
            String::new(),
            "packages/api".to_string(),
            "services".to_string(),
            "apps-extra/web".to_string(),
        ],
    );
    assert_eq!(missing, vec![".".to_string(), "apps".to_string()]);
}
