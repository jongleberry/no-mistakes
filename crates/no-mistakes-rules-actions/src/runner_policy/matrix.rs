use super::matrix_expand::{expand_matrix_for_paths, literal_matrix_survives, LiteralSurvival};
use crate::script_expressions::interpolated_expression_end;
use serde_yaml::{Mapping, Value};
use std::collections::BTreeSet;

pub(crate) mod commands;
mod render;

pub use render::{lookup_value_path, scalar_string, LookupBudget, LookupError, MAX_LOOKUP_WORK};

pub enum RunsOn {
    Labels(BTreeSet<String>),
    Partial {
        labels: BTreeSet<String>,
        reason: String,
    },
    ArrayWithLabels {
        labels: BTreeSet<String>,
        reason: Option<String>,
    },
    LiteralWithUncertainty {
        label: String,
        reason: String,
        membership_known: bool,
    },
    Array,
    Unanalyzable(String),
}

enum Segment<'a> {
    Literal(&'a str),
    MatrixPath(Vec<&'a str>),
}
pub fn resolve_runs_on(job: &Mapping, runs_on: &Value) -> RunsOn {
    match runs_on {
        Value::Sequence(_) => RunsOn::Array,
        Value::Mapping(map) => {
            let mapping_reason = "`runs-on` uses a mapping instead of a single runner label string";
            match map.get("labels") {
                Some(Value::Sequence(_)) => return RunsOn::Array,
                Some(Value::String(raw)) if raw.contains("${{") => match resolve_string(job, raw) {
                    RunsOn::Array => return RunsOn::Array,
                    mixed @ RunsOn::ArrayWithLabels { .. } => return mixed,
                    RunsOn::Labels(labels) if labels.is_empty() || map.len() == 1 => {
                        return RunsOn::Labels(labels);
                    }
                    RunsOn::Labels(labels) => {
                        return RunsOn::Partial {
                            labels,
                            reason: mapping_reason.into(),
                        }
                    }
                    partial @ RunsOn::Partial { .. } => return partial,
                    _ => {}
                },
                _ => {}
            }
            RunsOn::Unanalyzable(mapping_reason.into())
        }
        Value::String(raw) => resolve_string(job, raw),
        _ => RunsOn::Unanalyzable("`runs-on` is not a string".into()),
    }
}
fn resolve_string(job: &Mapping, raw: &str) -> RunsOn {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return RunsOn::Unanalyzable("`runs-on` is empty".into());
    }
    if !trimmed.contains("${{") {
        return match literal_matrix_survives(job) {
            Ok(LiteralSurvival::Exists) => RunsOn::Labels(BTreeSet::from([trimmed.to_string()])),
            Ok(LiteralSurvival::Empty) => RunsOn::Labels(BTreeSet::new()),
            Ok(LiteralSurvival::ExistsWithUncertainty(reason)) => RunsOn::LiteralWithUncertainty {
                label: trimmed.to_owned(),
                reason,
                membership_known: true,
            },
            Err(reason) => RunsOn::LiteralWithUncertainty {
                label: trimmed.to_owned(),
                reason,
                membership_known: false,
            },
        };
    }
    let segments = match parse_template(trimmed) {
        Ok(segments) => segments,
        Err(reason) => return RunsOn::Unanalyzable(reason),
    };
    let paths: Vec<&[&str]> = segments
        .iter()
        .filter_map(|s| match s {
            Segment::MatrixPath(path) => Some(path.as_slice()),
            Segment::Literal(_) => None,
        })
        .collect();
    let expanded = match expand_matrix_for_paths(job, &paths) {
        Ok(expanded) => expanded,
        Err(reason) => return RunsOn::Unanalyzable(reason),
    };
    render::render_rows(expanded, &segments)
}
fn parse_template(text: &str) -> Result<Vec<Segment<'_>>, String> {
    let mut segments = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("${{") {
        if start > 0 {
            segments.push(Segment::Literal(&rest[..start]));
        }
        let after_open = &rest[start + 3..];
        let Some(end) = interpolated_expression_end(after_open) else {
            return Err("`runs-on` contains an unclosed `${{` expression".into());
        };
        let expr = after_open[..end].trim();
        let path = parse_matrix_path(expr).ok_or_else(|| {
            format!("`runs-on` expression `${{{{ {expr} }}}}` cannot be resolved statically")
        })?;
        segments.push(Segment::MatrixPath(path));
        rest = &after_open[end + 2..];
    }
    if !rest.is_empty() {
        segments.push(Segment::Literal(rest));
    }
    Ok(segments)
}

pub(crate) fn parse_matrix_path(expr: &str) -> Option<Vec<&str>> {
    let (head, tail) = expr.split_once('.')?;
    if !head.eq_ignore_ascii_case("matrix") {
        return None;
    }
    let parts: Vec<&str> = tail.split('.').collect();
    let ok = |p: &&str| {
        !p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    };
    (!parts.is_empty() && parts.iter().all(ok)).then_some(parts)
}

#[cfg(test)]
mod tests;
