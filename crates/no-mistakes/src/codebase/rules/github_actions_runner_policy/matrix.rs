use super::matrix_expand::{expand_matrix, unoverwritten_base_rows, Row};
use crate::codebase::rules::github_actions_workflow_files::interpolated_expression_end;
use serde_yaml::{Mapping, Value};
use std::collections::BTreeSet;

mod render;

pub(super) enum RunsOn {
    Labels(BTreeSet<String>),
    Partial { labels: BTreeSet<String>, reason: String },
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
            if map.get("labels").is_some_and(Value::is_sequence)
                || map.get("labels").and_then(Value::as_str).is_some_and(|raw| {
                    raw.contains("${{") && matches!(resolve_string(job, raw), RunsOn::Array)
                })
            {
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
    let expanded = match expand_matrix(job) {
        Ok(expanded) => expanded,
        Err(reason) => {
            let roots: Vec<&str> = segments.iter().filter_map(|s| match s {
                Segment::MatrixPath(path) => Some(path[0]),
                Segment::Literal(_) => None,
            }).collect();
            let has_arr = unoverwritten_base_rows(job, &roots).is_some_and(|base| {
                base.iter().any(|row| segments.iter().any(|s| matches!(s, Segment::MatrixPath(p) if matches!(lookup_path(row, p), Ok(Some(Value::Sequence(_)))))))
            });
            return if has_arr { RunsOn::Array } else { RunsOn::Unanalyzable(reason) };
        }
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

fn parse_matrix_path(expr: &str) -> Option<Vec<&str>> {
    let (head, tail) = expr.split_once('.')?;
    if !head.eq_ignore_ascii_case("matrix") {
        return None;
    }
    let parts: Vec<&str> = tail.split('.').collect();
    let ok = |p: &&str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    (!parts.is_empty() && parts.iter().all(ok)).then_some(parts)
}

fn lookup_path<'a>(
    row: &Row<'a>,
    path: &[&str],
) -> Result<Option<&'a Value>, ()> {
    let Some((_, &value)) = row.iter().find(|(k, _)| k.eq_ignore_ascii_case(path[0])) else {
        return Ok(None);
    };
    let mut current = value;
    for key in &path[1..] {
        if current.as_str().is_some_and(|s| s.contains("${{")) {
            return Err(());
        }
        let Some(map) = current.as_mapping() else {
            return Ok(None);
        };
        if map.contains_key("<<") {
            return Err(());
        }
        let Some((_, next)) = map.iter().find(|(k, _)| k.as_str().is_some_and(|n| n.eq_ignore_ascii_case(key))) else {
            return Ok(None);
        };
        current = next;
    }
    Ok(Some(current))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
