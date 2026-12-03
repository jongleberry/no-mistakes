use super::{read_workflow_source, RuleFinding, SourceStore, RULE_ID};
use std::path::Path;

pub(super) fn read_permissions_workflow(
    root: &Path,
    path: &Path,
    sources: &SourceStore,
    enforce_containment: bool,
) -> Result<std::sync::Arc<str>, Box<RuleFinding>> {
    if enforce_containment {
        let inside = sources.workflow_in_root(root, path).map_err(|error| {
            Box::new(crate::codebase::rules::source_access::read_failure(
                root, path, RULE_ID, &error,
            ))
        })?;
        if !inside {
            return Err(Box::new(
                crate::codebase::rules::source_access::unanalyzable_source(
                    root,
                    path,
                    RULE_ID,
                    format_args!("workflow resolves outside the checkout"),
                ),
            ));
        }
    }
    read_workflow_source(root, path, sources, RULE_ID)
}
