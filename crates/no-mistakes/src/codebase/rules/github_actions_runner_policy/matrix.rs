use super::matrix_expand::{expand_matrix, unoverwritten_base_rows};
use crate::codebase::rules::github_actions_workflow_files::interpolated_expression_end;
use serde_yaml::{Mapping, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(super) enum RunsOn {
    Labels(BTreeSet<String>),
    Array,
    Unanalyzable(String),
}

enum Segment<'a> {
    Literal(&'a str),
    MatrixPath(Vec<&'a str>),
}

pub(super) fn resolve_runs_on(job: &Mapping, runs_on: &Value) -> RunsOn {
    match runs_on {
        Value::Sequence(_) => RunsOn::Array,
        Value::Mapping(map) => {
            if map.get("labels").is_some_and(Value::is_sequence) {
                RunsOn::Array
            } else {
                RunsOn::Unanalyzable(
                    "`runs-on` uses a mapping instead of a single runner label string".into(),
                )
            }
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
        return RunsOn::Labels(BTreeSet::from([trimmed.to_string()]));
    }
    let segments = match parse_template(trimmed) {
        Ok(segments) => segments,
        Err(reason) => return RunsOn::Unanalyzable(reason),
    };
    let rows = match expand_matrix(job) {
        Ok(rows) => rows,
        Err(reason) => {
            let roots: Vec<&str> = segments
                .iter()
                .filter_map(|s| match s {
                    Segment::MatrixPath(path) => Some(path[0]),
                    Segment::Literal(_) => None,
                })
                .collect();
            if unoverwritten_base_rows(job, &roots).is_some_and(|base| {
                base.iter().any(|row| {
                    segments.iter().any(|s| {
                        matches!(s, Segment::MatrixPath(p) if matches!(lookup_path(row, p), Some(Value::Sequence(_))))
                    })
                })
            }) {
                return RunsOn::Array;
            }
            return RunsOn::Unanalyzable(reason);
        }
    };
    render_rows(&rows, &segments)
}

fn render_rows(rows: &[BTreeMap<String, Value>], segments: &[Segment<'_>]) -> RunsOn {
    let mut labels = BTreeSet::new();
    let mut unresolved: Option<String> = None;
    for row in rows {
        let mut rendered = String::new();
        let mut row_unresolved = false;
        for segment in segments {
            match segment {
                Segment::Literal(text) => rendered.push_str(text),
                Segment::MatrixPath(path) => match lookup_path(row, path) {
                    Some(Value::Sequence(_)) => return RunsOn::Array,
                    Some(value) => match scalar_string(value) {
                        Some(text) if !text.contains("${{") => rendered.push_str(&text),
                        _ => {
                            unresolved.get_or_insert_with(|| {
                                format!(
                                    "matrix value for `matrix.{}` is not a static scalar",
                                    path.join(".")
                                )
                            });
                            row_unresolved = true;
                        }
                    },
                    None => {}
                },
            }
        }
        if row_unresolved {
            continue;
        }
        let label = rendered.trim();
        if label.is_empty() {
            unresolved.get_or_insert_with(|| {
                "matrix expansion produced an empty runner label".to_string()
            });
            continue;
        }
        labels.insert(label.to_string());
    }
    if let Some(reason) = unresolved {
        return RunsOn::Unanalyzable(reason);
    }
    RunsOn::Labels(labels)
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

fn parse_matrix_path(expr: &str) -> Option<Vec<&str>> {
    let tail = expr.strip_prefix("matrix.")?;
    let parts: Vec<&str> = tail.split('.').collect();
    let valid = !parts.is_empty()
        && parts.iter().all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        });
    valid.then_some(parts)
}

fn lookup_path<'a>(row: &'a BTreeMap<String, Value>, path: &[&str]) -> Option<&'a Value> {
    let mut current = row
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(path[0]))?
        .1;
    for key in &path[1..] {
        current = current.as_mapping()?.get(*key)?;
    }
    Some(current)
}

fn scalar_string(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}
