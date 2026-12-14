#![cfg(test)]

mod discovery_visibility;

use super::env_query::analyze_env;
use super::impact::analyze_impact;
use super::{discover_workflow_files, load, relative_slash};
use crate::config::v2::load_v2_config;
use crate::config::v2::schema::CiConfig;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/ci-graph")
            .join(name),
    )
}

fn changed(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|p| p.to_string()).collect()
}

#[test]
fn custom_workflow_dir_from_config() {
    let root = fixture("custom-dir");
    let config = load_v2_config(&root, None).unwrap();
    assert_eq!(config.ci.workflow_dirs, vec!["ci-pipelines".to_string()]);
    let set = load(&root, &config.ci);
    assert_eq!(set.workflows.len(), 1);
    let report = analyze_impact(&set, &changed(&["lib/x.ts"]));
    assert_eq!(report.workflows.len(), 1);
}

#[test]
fn discovery_uses_git_visibility_and_keeps_tracked_ignored_workflows() {
    let dir = crate::test_support::materialize_gitignore_fixture("auto-discovery");
    crate::test_support::git_init(dir.path());
    crate::test_support::git_add_all(dir.path());
    crate::test_support::git_add_force(dir.path(), &[".github/workflows/tracked-ignored.yml"]);

    let files: Vec<String> = discover_workflow_files(dir.path(), &CiConfig::default())
        .iter()
        .map(|path| relative_slash(dir.path(), path))
        .collect();

    assert!(files.contains(&".github/workflows/visible.yml".to_string()));
    assert!(files.contains(&".github/workflows/tracked-ignored.yml".to_string()));
    assert!(files.contains(&".github/workflows/broken.yml".to_string()));
    assert!(!files.contains(&".github/workflows/ignored.yml".to_string()));
    assert!(analyze_env(dir.path(), &CiConfig::default(), "IGNORED_ENV")
        .files
        .is_empty());
    assert!(
        !analyze_env(dir.path(), &CiConfig::default(), "TRACKED_IGNORED_ENV")
            .files
            .is_empty()
    );
}
