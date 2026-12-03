use super::RULE_ID;
use crate::codebase::rules::source_access;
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
    let canonical_root = root
        .canonicalize()
        .map_err(|error| Box::new(source_access::read_failure(root, path, RULE_ID, &error)))?;
    let canonical_path = path
        .canonicalize()
        .map_err(|error| Box::new(source_access::read_failure(root, path, RULE_ID, &error)))?;
    if !canonical_path.starts_with(&canonical_root) {
        return Err(Box::new(source_access::unanalyzable_source(
            root,
            path,
            RULE_ID,
            format_args!("workflow resolves outside the checkout"),
        )));
    }
    let source = sources
        .read_source_path(&canonical_path)
        .map_err(|error| Box::new(source_access::read_failure(root, path, RULE_ID, &error)))?;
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

#[derive(Debug)]
pub(super) enum RunnerValues {
    Projected(Mapping, Value),
    LiteralWithUnknownMembership(String),
}

pub(super) const MATRIX_PROJECTION_LIMIT: &str =
    "`strategy.matrix` exceeds the runner YAML projection limit";

#[derive(Debug, PartialEq, Eq)]
enum ProjectionError {
    BudgetExceeded,
    Unsupported,
}

pub(super) fn runner_values(
    document: &Document,
    job: usize,
    runner: usize,
) -> Result<RunnerValues, &'static str> {
    const PROJECTION_LIMIT: &str =
        "runner YAML exceeds the projection limit or contains an unsupported value";
    let mut remaining = 1024 * 1024;
    let key = Value::String("labels".into());
    let labels = unique_field(document, runner, "labels")
        .map_err(|()| "`runs-on` repeats the `labels` key")?;
    let runs_on = if let Some(entries) = document.mapping(runner) {
        let mut map = Mapping::new();
        if let Some(labels) = labels {
            map.insert(
                key,
                runner_value(document, labels, &mut remaining).map_err(|_| PROJECTION_LIMIT)?,
            );
            if entries.len() > 2 {
                // The resolver only needs to know that another field is present.
                map.insert(Value::Null, Value::Null);
            }
        }
        Value::Mapping(map)
    } else {
        runner_value(document, runner, &mut remaining).map_err(|_| PROJECTION_LIMIT)?
    };
    let mut projected_job = Mapping::new();
    if matches!(&runs_on, Value::String(_))
        || labels
            .and_then(|id| document.scalar(id))
            .is_some_and(|value| value.contains("${{"))
    {
        if let Some(strategy) = document.field(job, "strategy") {
            if document.mapping(strategy).is_none() {
                return Err("`strategy` is not a mapping");
            }
            let mut map = Mapping::new();
            if document.field(strategy, "<<").is_some() {
                map.insert(Value::String("<<".into()), Value::Null);
            } else if let Some(matrix) = unique_field(document, strategy, "matrix")
                .map_err(|()| "`strategy` repeats the `matrix` key")?
            {
                let matrix = match value(document, matrix, 0, &mut remaining) {
                    Ok(matrix) => matrix,
                    Err(ProjectionError::BudgetExceeded) => {
                        return match runs_on {
                            Value::String(label)
                                if !label.trim().is_empty() && !label.contains("${{") =>
                            {
                                Ok(RunnerValues::LiteralWithUnknownMembership(label))
                            }
                            _ => Err(PROJECTION_LIMIT),
                        };
                    }
                    Err(ProjectionError::Unsupported) => return Err(PROJECTION_LIMIT),
                };
                map.insert(Value::String("matrix".into()), matrix);
            }
            projected_job.insert(Value::String("strategy".into()), Value::Mapping(map));
        }
    }
    Ok(RunnerValues::Projected(projected_job, runs_on))
}

fn unique_field(document: &Document, id: usize, name: &str) -> Result<Option<usize>, ()> {
    let Some((key, value)) = document.field_pair(id, name) else {
        return Ok(None);
    };
    if document
        .last_field_pair(id, name)
        .is_some_and(|(last, _)| last != key)
    {
        return Err(());
    }
    Ok(Some(value))
}

fn runner_value(
    document: &Document,
    id: usize,
    remaining: &mut usize,
) -> Result<Value, ProjectionError> {
    if document.sequence(id).is_some() {
        return Ok(Value::Sequence(Vec::new()));
    }
    value(document, id, 0, remaining)
}

fn value(
    document: &Document,
    id: usize,
    depth: usize,
    remaining: &mut usize,
) -> Result<Value, ProjectionError> {
    if depth >= 128 {
        return Err(ProjectionError::Unsupported);
    }
    let node = document.resolved(id);
    let primitive = document.primitive_value(id);
    let bytes = match (&node.kind, primitive) {
        (Kind::String(text), _) | (_, Some(Value::String(text))) => text.len(),
        _ => 0,
    };
    *remaining = remaining
        .checked_sub(std::mem::size_of::<Value>() + bytes)
        .ok_or(ProjectionError::BudgetExceeded)?;
    let mut child = |id| value(document, id, depth + 1, remaining);
    Ok(match &node.kind {
        Kind::Mapping(children) => {
            let mut mapping = Mapping::new();
            for &[key, item] in children.as_chunks::<2>().0 {
                if mapping.insert(child(key)?, child(item)?).is_some() {
                    return Err(ProjectionError::Unsupported);
                }
            }
            Value::Mapping(mapping)
        }
        Kind::Sequence(children) => Value::Sequence(
            children
                .iter()
                .copied()
                .map(child)
                .collect::<Result<_, _>>()?,
        ),
        Kind::String(text) => primitive
            .cloned()
            .unwrap_or_else(|| Value::String(text.clone())),
        Kind::Other if node.primitive.is_none() => Value::Null,
        Kind::Other => primitive.ok_or(ProjectionError::Unsupported)?.clone(),
        Kind::Alias(_) => return Err(ProjectionError::Unsupported),
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
