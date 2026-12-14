use crate::ci_workflows::{
    ParsedWorkflowSet, WorkflowDocumentError, WorkflowDocumentErrorKind, WorkflowSnapshot,
    WorkflowYamlSource,
};
use no_mistakes_rule_kernel::config::ci_checks::CiConfig;
use serde_yaml::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use tempfile::TempDir;

pub(crate) struct FsWorkflowSnapshot;

impl WorkflowSnapshot for FsWorkflowSnapshot {
    fn visible_paths_for(&self, dir: &Path) -> Arc<Vec<PathBuf>> {
        if !dir.exists() {
            return Arc::new(Vec::new());
        }
        let paths = ignore::WalkBuilder::new(dir)
            .hidden(false)
            .ignore(false)
            .git_ignore(false)
            .git_global(false)
            .git_exclude(false)
            .require_git(false)
            .parents(false)
            .build()
            .filter_map(Result::ok)
            .filter(|entry| entry.path() != dir)
            .map(|entry| entry.into_path())
            .collect();
        Arc::new(paths)
    }
}

pub(crate) struct FsWorkflowYamlSource;

impl WorkflowYamlSource for FsWorkflowYamlSource {
    fn parse_workflow_yaml(&self, path: &Path) -> Result<Arc<Value>, WorkflowDocumentError> {
        let source = std::fs::read_to_string(path).map_err(|error| WorkflowDocumentError {
            kind: WorkflowDocumentErrorKind::Read,
            message: error.to_string(),
        })?;
        serde_yaml::from_str::<Value>(&source)
            .map(Arc::new)
            .map_err(|error| WorkflowDocumentError {
                kind: WorkflowDocumentErrorKind::Parse,
                message: error.to_string(),
            })
    }

    fn read_workflow_source(&self, path: &Path) -> Option<Arc<str>> {
        std::fs::read_to_string(path).ok().map(Arc::from)
    }
}

pub(crate) fn parsed_workflows(root: &Path, ci: &CiConfig) -> ParsedWorkflowSet {
    ParsedWorkflowSet::load_from_snapshot_and_sources(
        root,
        ci,
        &FsWorkflowSnapshot,
        &FsWorkflowYamlSource,
    )
}

pub(crate) fn parsed_workflows_from_paths(
    root: &Path,
    paths: impl IntoIterator<Item = PathBuf>,
) -> ParsedWorkflowSet {
    ParsedWorkflowSet::from_paths_and_sources(root, paths, &FsWorkflowYamlSource)
}

pub(crate) fn load_workflow_set(root: &Path, ci: &CiConfig) -> crate::ci_graph::WorkflowSet {
    crate::ci_graph::WorkflowSet::from_parsed(&parsed_workflows(root, ci))
}

pub(crate) fn discover_workflow_files(root: &Path, ci: &CiConfig) -> Vec<PathBuf> {
    crate::ci_graph::discover_workflow_files_from_snapshot(root, ci, &FsWorkflowSnapshot)
}

pub(crate) fn analyze_env(root: &Path, ci: &CiConfig, var: &str) -> crate::ci_graph::CiEnvReport {
    crate::ci_graph::analyze_env_from_parsed(&parsed_workflows(root, ci), var)
}

pub(crate) fn materialize_workflow_topology_impact_fixture(name: &str) -> TempDir {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/workflow-topology-impact")
        .join(name);
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().join("base");
    git_init(&root);
    git_commit_all(&root, "base");
    replace_tree(&root, &fixture.path().join("head"));
    git_commit_all(&root, "head");
    fixture
}

fn materialize_saved_fixture(source: &Path) -> TempDir {
    let destination = TempDir::new().expect("create fixture destination");
    copy_tree(source, destination.path());
    destination
}

fn replace_tree(root: &Path, source: &Path) {
    let git_dir = root.join(".git");
    let mut paths = ignore::WalkBuilder::new(root)
        .hidden(false)
        .ignore(false)
        .git_ignore(false)
        .git_global(false)
        .git_exclude(false)
        .require_git(false)
        .parents(false)
        .build()
        .map(Result::unwrap)
        .map(|entry| entry.into_path())
        .filter(|path| path != root && !path.starts_with(&git_dir))
        .collect::<Vec<_>>();
    paths.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
    for path in paths {
        if path.is_dir() {
            std::fs::remove_dir(path).unwrap();
        } else {
            std::fs::remove_file(path).unwrap();
        }
    }
    copy_tree(source, root);
}

fn copy_tree(source: &Path, destination: &Path) {
    for entry in ignore::WalkBuilder::new(source)
        .hidden(false)
        .ignore(false)
        .git_ignore(false)
        .git_global(false)
        .git_exclude(false)
        .require_git(false)
        .parents(false)
        .build()
        .map(Result::unwrap)
        .filter(|entry| entry.path() != source)
    {
        let target = destination.join(entry.path().strip_prefix(source).unwrap());
        if entry.file_type().is_some_and(|kind| kind.is_dir()) {
            std::fs::create_dir_all(target).unwrap();
        } else {
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn git_init(root: &Path) {
    run_git(root, &["init", "-q", "--initial-branch=main"]);
}

fn git_commit_all(root: &Path, message: &str) {
    run_git(root, &["add", "."]);
    run_git(
        root,
        &[
            "-c",
            "user.name=no-mistakes tests",
            "-c",
            "user.email=no-mistakes-tests@example.invalid",
            "commit",
            "-q",
            "-m",
            message,
        ],
    );
}

pub(crate) fn workflow_topology_fixture(name: &str) -> PathBuf {
    no_mistakes_rule_kernel::paths::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/workflow-topology")
            .join(name),
    )
}

fn run_git(root: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "git {} failed: {stderr}",
        args.join(" ")
    );
}
