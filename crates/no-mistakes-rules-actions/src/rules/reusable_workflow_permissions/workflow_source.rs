use super::read_workflow_source;
use super::ActionsRuleHost;
use super::RULE_ID;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::{read_failure, unanalyzable_source};
use std::path::Path;
use std::sync::Arc;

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
    host: &impl ActionsRuleHost,
    path: &Path,
) -> Result<Arc<str>, WorkflowReadError> {
    let root = host.root();
    if host.workflow_is_guarded(path) {
        let inside = host.workflow_in_root(path).map_err(|error| {
            WorkflowReadError::ReadFailure(Box::new(read_failure(root, path, RULE_ID, &error)))
        })?;
        if !inside {
            return Err(WorkflowReadError::OutsideCheckout(Box::new(
                unanalyzable_source(
                    root,
                    path,
                    RULE_ID,
                    format_args!("workflow resolves outside the checkout"),
                ),
            )));
        }
    }
    read_workflow_source(host, path, RULE_ID).map_err(WorkflowReadError::ReadFailure)
}
