use no_mistakes_rule_kernel::config::ci_checks::CiConfig;
use no_mistakes_workflow_topology::ci_workflows::{
    ParsedWorkflowSet, WorkflowDocumentError, WorkflowDocumentErrorKind, WorkflowSnapshot,
    WorkflowYamlSource,
};
use no_mistakes_workflow_topology::workflow_topology::{
    load_workflow_topology_from_parsed, model::WorkflowTopology,
};
use serde_yaml::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) struct FsSnapshot;

impl WorkflowSnapshot for FsSnapshot {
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

pub(super) struct FsYamlSource;

impl WorkflowYamlSource for FsYamlSource {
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

pub(super) fn parsed_workflows(root: &Path, ci: &CiConfig) -> ParsedWorkflowSet {
    ParsedWorkflowSet::load_from_snapshot_and_sources(root, ci, &FsSnapshot, &FsYamlSource)
}

pub(super) fn load_workflow_topology(
    root: &Path,
    ci: &CiConfig,
    filters: &[String],
) -> WorkflowTopology {
    let parsed = parsed_workflows(root, ci);
    load_workflow_topology_from_parsed(root, ci, &parsed, filters)
}
