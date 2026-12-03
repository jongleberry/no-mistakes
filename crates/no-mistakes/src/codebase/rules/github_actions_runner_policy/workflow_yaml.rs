use super::RULE_ID;
use crate::codebase::rules::{github_actions_workflow_files::read_workflow_source, source_access};
use crate::codebase::ts_source::SourceStore;
use crate::codebase::yaml_document::{Document, Kind};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde_yaml::{Mapping, Value};
use std::path::Path;
use std::sync::Arc;

pub(super) fn load(
    root: &Path,
    path: &Path,
    sources: &SourceStore,
) -> Result<Arc<Document>, Box<RuleFinding>> {
    let source = read_workflow_source(root, path, sources, RULE_ID)?;
    sources
        .parse_loaded_positional_yaml(path, &source)
        .map_err(|line| {
            let mut finding = source_access::unanalyzable_source(
                root,
                path,
                RULE_ID,
                format_args!("YAML could not be parsed as a single workflow document"),
            );
            finding.line = line;
            Box::new(finding)
        })
}

pub(super) fn mapping(document: &Document, id: usize, remaining: &mut usize) -> Option<Mapping> {
    match value(document, id, 0, remaining)? {
        Value::Mapping(mapping) => Some(mapping),
        _ => None,
    }
}

fn value(document: &Document, id: usize, depth: usize, remaining: &mut usize) -> Option<Value> {
    if depth >= 128 {
        return None;
    }
    *remaining = remaining.checked_sub(1)?;
    let node = document.resolved(id);
    let mut child = |id| value(document, id, depth + 1, remaining);
    Some(match &node.kind {
        Kind::Mapping(children) => {
            let mut mapping = Mapping::new();
            for &[key, item] in children.as_chunks::<2>().0 {
                if mapping.insert(child(key)?, child(item)?).is_some() {
                    return None;
                }
            }
            Value::Mapping(mapping)
        }
        Kind::Sequence(children) => {
            Value::Sequence(children.iter().copied().map(child).collect::<Option<_>>()?)
        }
        Kind::String(text) => Value::String(text.clone()),
        Kind::Other => node.primitive.as_deref().map_or(Some(Value::Null), |text| {
            serde_yaml::from_str::<Value>(text).ok().filter(|value| value.is_bool() || value.is_number())
        })?,
        Kind::Alias(_) => return None,
    })
}
