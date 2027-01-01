use super::test_support::{fixture_root, package_files, project_config};
use super::*;
#[path = "tests_selection.rs"]
mod tests_selection;

fn load_workspace(
    root: &Path,
    target_roots: &[PathBuf],
    files: &[PathBuf],
) -> anyhow::Result<no_mistakes_core::codebase::workspaces::WorkspaceMap> {
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(files);
    workspace::load_workspace_with_sources(root, target_roots, files, &sources)
}

#[test]
fn project_scoped_rule_loads_workspace_from_project_root() {
    let root = fixture_root("project-local-workspace");
    let files = package_files(
        &root,
        &[
            "frontend/pnpm-workspace.yaml",
            "frontend/packages/app/package.json",
            "frontend/packages/domain/package.json",
        ],
    );
    let config = project_config(
        "frontend",
        "frontend",
        "packages: [\"@acme/app\"]\nforbidden: [\"@acme/secret\"]\n",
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
fn project_scoped_package_root_loads_repository_workspace() {
    let root = fixture_root("project-package-root-workspace");
    let files = package_files(&root, &["pnpm-workspace.yaml", "packages/app/package.json"]);
    let config = project_config(
        "app",
        "packages/app",
        "packages: [\"@acme/app\"]\nforbidden: [\"@acme/secret\"]\n",
    );

    let findings = check_with_files(&root, &config, &files).unwrap();

    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, "packages/app/package.json");
    assert_eq!(
        findings[0].import.as_deref(),
        Some("@acme/app -> @acme/secret")
    );
}

#[test]
fn load_workspace_defaults_to_repository_root_when_target_roots_are_empty() {
    let root = fixture_root("pass");
    let files = package_files(&root, &["package.json", "packages/app/package.json"]);

    let workspace = load_workspace(&root, &[], &files).unwrap();
    let names: Vec<_> = workspace
        .packages
        .iter()
        .map(|package| package.name.as_str())
        .collect();

    assert_eq!(names, vec!["@acme/app", "workspace-root"]);
}
