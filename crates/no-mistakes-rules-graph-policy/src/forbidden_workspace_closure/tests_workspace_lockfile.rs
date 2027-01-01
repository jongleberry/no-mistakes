use super::test_support::{fixture_root, package_files, project_config};
use super::*;

#[test]
fn project_scoped_relative_lockfile_resolves_from_project_root() {
    let root = fixture_root("project-local-workspace");
    let files = package_files(
        &root,
        &[
            "frontend/pnpm-workspace.yaml",
            "frontend/pnpm-lock.yaml",
            "frontend/packages/app/package.json",
            "frontend/packages/domain/package.json",
        ],
    );
    let config = project_config(
        "frontend",
        "frontend",
        "packages: [\"@acme/app\"]\nforbidden: [\"@acme/secret\"]\nlockfile: pnpm-lock.yaml\n",
    );

    let findings = check_with_files(&root, &config, &files).unwrap();

    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, "frontend/packages/domain/package.json");
    assert_eq!(
        findings[0].import.as_deref(),
        Some("@acme/app -> @acme/domain -> @acme/secret")
    );
}

#[test]
fn project_scoped_relative_lockfile_falls_back_to_repository_root() {
    assert_package_root_lockfile("pnpm-lock.yaml");
}

#[test]
fn project_scoped_parent_relative_lockfile_normalizes_importer_root() {
    assert_package_root_lockfile("../../pnpm-lock.yaml");
}

fn assert_package_root_lockfile(lockfile: &str) {
    let root = fixture_root("project-package-root-workspace");
    let files = package_files(
        &root,
        &[
            "pnpm-workspace.yaml",
            "pnpm-lock.yaml",
            "packages/app/package.json",
        ],
    );
    let config = project_config(
        "app",
        "packages/app",
        &format!(
            "packages: [\"@acme/app\"]\nforbidden: [\"@acme/secret\"]\nlockfile: {lockfile}\n"
        ),
    );

    let findings = check_with_files(&root, &config, &files).unwrap();

    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, "packages/app/package.json");
    assert_eq!(
        findings[0].import.as_deref(),
        Some("@acme/app -> @acme/secret")
    );
}
