use super::RULE_ID;
use crate::codebase::rules::source_access;
use crate::codebase::ts_source::SourceStore;
use crate::codebase::yaml_document::Document;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;
use std::sync::Arc;

pub(super) fn load(
    root: &Path,
    path: &Path,
    sources: &SourceStore,
) -> Result<Arc<Document>, Box<RuleFinding>> {
    sources.guard_workflows([path.to_path_buf()]);
    let inside = sources
        .workflow_in_root(root, path)
        .map_err(|error| Box::new(source_access::read_failure(root, path, RULE_ID, &error)))?;
    if !inside {
        return Err(Box::new(source_access::unanalyzable_source(
            root,
            path,
            RULE_ID,
            format_args!("workflow resolves outside the checkout"),
        )));
    }
    let source = sources
        .read_source_path(path)
        .map_err(|error| Box::new(source_access::read_failure(root, path, RULE_ID, &error)))?;
    sources
        .parse_loaded_positional_yaml(path, &source)
        .map_err(|error| {
            let mut finding = source_access::unanalyzable_source(
                root,
                path,
                RULE_ID,
                format_args!("YAML could not be parsed as a single workflow document"),
            );
            finding.line = error.line();
            Box::new(finding)
        })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
