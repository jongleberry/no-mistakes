use super::*;
use crate::test_support::fixture_text;

fn fixture(name: &str) -> String {
    fixture_text(format!("fixtures/lockfile/pnpm-parser/{name}.yaml"))
}

#[test]
fn test_parse_sample_lock() {
    let packages = parse_pnpm_lock(&fixture("sample"));
    assert_eq!(packages.len(), 5);

    let find = |key: &str| {
        packages
            .iter()
            .find(|p| p.key == key)
            .map(|p| p.resolution_kind.as_str())
    };

    assert_eq!(find("lodash@4.17.21"), Some("integrity"));
    assert_eq!(find("github.com/org/repo"), Some("repo"));
    assert_eq!(find("some-tarball@1.0.0"), Some("tarball"));
    assert_eq!(find("local-pkg@1.0.0"), Some("directory"));
    assert_eq!(find("no-resolution@1.0.0"), Some(""));
}

#[test]
fn test_empty_content() {
    let packages = parse_pnpm_lock(&fixture("empty-content"));
    assert!(packages.is_empty());
}

#[test]
fn test_no_packages_section() {
    let content = fixture("no-packages-section");
    let packages = parse_pnpm_lock(&content);
    assert!(packages.is_empty());
}

#[test]
fn test_invalid_yaml() {
    let packages = parse_pnpm_lock(&fixture("invalid-yaml"));
    assert!(packages.is_empty());
}

#[test]
fn test_repo_priority_over_commit() {
    let content = fixture("repo-priority-over-commit");
    let packages = parse_pnpm_lock(&content);
    assert_eq!(packages.len(), 1);
    assert_eq!(packages[0].resolution_kind, "repo");
}

#[test]
fn test_commit_only() {
    let content = fixture("commit-only");
    let packages = parse_pnpm_lock(&content);
    assert_eq!(packages.len(), 1);
    assert_eq!(packages[0].resolution_kind, "commit");
}

#[test]
fn test_integrity_only_resolution() {
    let content = fixture("integrity-only-resolution");
    let packages = parse_pnpm_lock(&content);
    assert_eq!(packages.len(), 1);
    assert_eq!(packages[0].resolution_kind, "integrity");
}

#[test]
fn test_resolution_with_unknown_key_returns_empty() {
    let content = fixture("resolution-with-unknown-key-returns-empty");
    let packages = parse_pnpm_lock(&content);
    assert_eq!(packages.len(), 1);
    assert_eq!(packages[0].resolution_kind, "");
}

#[test]
fn test_numeric_package_key() {
    // YAML treats bare integers as numbers when used as mapping keys.
    let content = fixture("numeric-package-key");
    let packages = parse_pnpm_lock(&content);
    assert_eq!(packages.len(), 1);
    assert_eq!(packages[0].key, "1234");
}

#[test]
fn test_bool_package_key() {
    let content = fixture("bool-package-key");
    let packages = parse_pnpm_lock(&content);
    assert_eq!(packages.len(), 1);
    assert_eq!(packages[0].key, "true");
}

#[test]
fn test_null_package_key() {
    let content = fixture("null-package-key");
    let packages = parse_pnpm_lock(&content);
    assert_eq!(packages.len(), 1);
    assert_eq!(packages[0].key, "");
}
