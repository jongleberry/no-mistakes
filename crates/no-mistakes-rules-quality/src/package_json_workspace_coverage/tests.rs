use super::patterns::{
    build_workspace_globset, normalize_relative_path, package_root_matches, unmatched_patterns,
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
fn package_root_matches_rejects_empty_and_prefix_collisions() {
    assert!(package_root_matches("packages/api", "packages"));
    assert!(package_root_matches("services", "services"));
    assert!(!package_root_matches("packages-extra/api", "packages"));
    assert!(!package_root_matches("", ""));
}

#[test]
fn package_findings_marks_unparsed_manifest_as_unanalyzable() {
    use std::collections::HashSet;
    use std::path::Path;

    let root = Path::new("/repo");
    let manifest_path = root.join("packages/broken/package.json");
    let empty = HashSet::new();
    let sets = super::CoverageSets {
        allowlist: &empty,
        workspace_dirs: &empty,
        covered_workspace_dirs: &empty,
    };
    let opts = super::Options {
        package_roots: vec!["packages".to_string()],
        allowlist: Vec::new(),
        require_named_package: true,
    };
    let findings = super::package_findings(
        root,
        &opts,
        &manifest_path,
        || None,
        Some((2, "EOF while parsing an object".to_string())),
        &sets,
    );
    assert_eq!(findings.len(), 2, "{findings:?}");
    assert_eq!(findings[0].line, 2);
    assert_eq!(findings[0].target.as_deref(), Some("unanalyzable"));
    assert!(findings[0]
        .message
        .contains("cannot be parsed as JSON, so its `name` field is not checked"));
    assert_eq!(findings[1].line, 1);
    assert_eq!(findings[1].target.as_deref(), Some("packages/broken"));
    assert!(findings[1]
        .message
        .contains("package directory is not covered by the workspace config"));

    let mut covered = HashSet::new();
    covered.insert("packages/broken".to_string());
    let covered_sets = super::CoverageSets {
        allowlist: &empty,
        workspace_dirs: &empty,
        covered_workspace_dirs: &covered,
    };
    let covered_findings = super::package_findings(
        root,
        &opts,
        &manifest_path,
        || None,
        Some((2, "EOF while parsing an object".to_string())),
        &covered_sets,
    );
    assert_eq!(covered_findings.len(), 1, "{covered_findings:?}");
    assert_eq!(covered_findings[0].target.as_deref(), Some("unanalyzable"));

    let unnamed_opts = super::Options {
        require_named_package: false,
        ..opts
    };
    let coverage_only =
        super::package_findings(root, &unnamed_opts, &manifest_path, || None, None, &sets);
    assert_eq!(coverage_only.len(), 1, "{coverage_only:?}");
    assert_eq!(coverage_only[0].target.as_deref(), Some("packages/broken"));
}
