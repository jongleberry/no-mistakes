use super::super::host::ActionsRuleHost;
use super::RULE_ID;
use crate::yaml_document::{Document, SingleDocumentError};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::{input_failure, read_failure, unanalyzable_source};
use std::path::Path;
use std::sync::Arc;

#[cfg(test)]
mod tests;

pub(super) fn load(
    host: &impl ActionsRuleHost,
    path: &Path,
) -> Result<Arc<Document>, Box<RuleFinding>> {
    let root = host.root();
    match host.workflow_in_root(path) {
        Ok(true) => {}
        Ok(false) => {
            return Err(Box::new(input_failure(
                root,
                path,
                RULE_ID,
                "workflow resolves outside the checkout",
                "keep the workflow file inside the repository",
            )));
        }
        Err(error) => {
            return Err(Box::new(read_failure(root, path, RULE_ID, &error)));
        }
    }
    let source = host
        .read_path(path)
        .map_err(|error| Box::new(read_failure(root, path, RULE_ID, &error)))?;
    host.parse_loaded_positional_yaml(path, &source)
        .map_err(|error| {
            let mut finding = match error {
                SingleDocumentError::Empty => input_failure(
                    root,
                    path,
                    RULE_ID,
                    "workflow document is empty",
                    "write the workflow or delete the file",
                ),
                _ => unanalyzable_source(
                    root,
                    path,
                    RULE_ID,
                    format_args!("YAML could not be parsed as a single workflow document"),
                ),
            };
            finding.line = error.line();
            Box::new(finding)
        })
}
