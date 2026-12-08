use super::{read_workflow_source, RuleFinding, SourceStore, RULE_ID};
use std::path::Path;

#[derive(Debug)]
pub(super) enum WorkflowReadError {
    OutsideCheckout(Box<RuleFinding>),
    ReadFailure(Box<RuleFinding>),
}

impl WorkflowReadError {
    pub(super) fn into_finding(self) -> Box<RuleFinding> {
        match self {
            Self::OutsideCheckout(finding) | Self::ReadFailure(finding) => finding,
        }
    }
}

pub(super) fn read_permissions_workflow(
    root: &Path,
    path: &Path,
    sources: &SourceStore,
) -> Result<std::sync::Arc<str>, WorkflowReadError> {
    if sources.workflow_is_guarded(path) {
        let inside = sources.workflow_in_root(root, path).map_err(|error| {
            WorkflowReadError::ReadFailure(Box::new(
                crate::codebase::rules::source_access::read_failure(root, path, RULE_ID, &error),
            ))
        })?;
        if !inside {
            return Err(WorkflowReadError::OutsideCheckout(Box::new(
                crate::codebase::rules::source_access::unanalyzable_source(
                    root,
                    path,
                    RULE_ID,
                    format_args!("workflow resolves outside the checkout"),
                ),
            )));
        }
    }
    read_workflow_source(root, path, sources, RULE_ID).map_err(WorkflowReadError::ReadFailure)
}
