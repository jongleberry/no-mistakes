use crate::yaml_document::{Document, Kind};
use serde_yaml::{Mapping, Value};

#[derive(Debug)]
pub enum RunnerValues {
    Projected(Mapping, Value),
    LiteralWithUnknownMembership(String),
}

pub const MATRIX_PROJECTION_LIMIT: &str =
    "`strategy.matrix` exceeds the runner YAML projection limit";

#[derive(Debug, PartialEq, Eq)]
enum ProjectionError {
    BudgetExceeded,
    Unsupported,
}

pub fn runner_values(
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
            if document.has_merge_key(strategy) {
                map.insert(Value::String("<<".into()), Value::Null);
            } else if let Some(matrix) = unique_field(document, strategy, "matrix")
                .map_err(|()| "`strategy` repeats the `matrix` key")?
            {
                let matrix = match value(document, matrix, 0, &mut remaining) {
                    Ok(matrix) => matrix,
                    Err(ProjectionError::BudgetExceeded | ProjectionError::Unsupported) => {
                        return match runs_on {
                            Value::String(label)
                                if !label.trim().is_empty() && !label.contains("${{") =>
                            {
                                Ok(RunnerValues::LiteralWithUnknownMembership(label))
                            }
                            _ => Err(PROJECTION_LIMIT),
                        };
                    }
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
                let projected_key = if document.is_merge_key(key) {
                    Value::String("<<".into())
                } else {
                    match child(key)? {
                        Value::String(text) if text == "<<" => literal_merge_like_key(),
                        other => other,
                    }
                };
                if mapping.insert(projected_key, child(item)?).is_some() {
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

pub(crate) fn literal_merge_like_key() -> Value {
    Value::Tagged(Box::new(serde_yaml::value::TaggedValue {
        tag: serde_yaml::value::Tag::new("!literal-key"),
        value: Value::String("<<".into()),
    }))
}

pub(crate) fn is_literal_merge_like_key(value: &Value) -> bool {
    matches!(
        value,
        Value::Tagged(tagged)
            if tagged.tag == "!literal-key" && tagged.value.as_str() == Some("<<")
    )
}

pub(crate) fn key_as_str(value: &Value) -> Option<&str> {
    if is_literal_merge_like_key(value) {
        Some("<<")
    } else {
        value.as_str()
    }
}

#[cfg(test)]
mod tests;
