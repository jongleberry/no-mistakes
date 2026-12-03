use super::matrix_expand::{expand_matrix, unoverwritten_base_rows};
use crate::codebase::rules::github_actions_workflow_files::interpolated_expression_end;
use serde_yaml::{Mapping, Value};
use std::collections::{BTreeMap, BTreeSet};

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
    let rows = match expand_matrix(job) {
        Ok(rows) => rows,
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
                    Ok(Some(Value::Sequence(_))) => return RunsOn::Array,
                    Ok(Some(value)) => match scalar_string(value) {
                        Some(text) if !text.contains("${{") => rendered.push_str(&text),
                        _ => {
                            let msg = format!("matrix value for `matrix.{}` is not a static scalar", path.join("."));
                            unresolved.get_or_insert(msg);
                            row_unresolved = true;
                        }
                    },
                    Ok(None) => {}
                    Err(()) => {
                        let msg = format!("matrix object for `matrix.{}` cannot be resolved statically", path.join("."));
                        unresolved.get_or_insert(msg);
                        row_unresolved = true;
                    }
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
        return if labels.is_empty() {
            RunsOn::Unanalyzable(reason)
        } else {
            RunsOn::Partial { labels, reason }
        };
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
    let (head, tail) = expr.split_once('.')?;
    if !head.eq_ignore_ascii_case("matrix") {
        return None;
    }
    let parts: Vec<&str> = tail.split('.').collect();
    let ok = |p: &&str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    (!parts.is_empty() && parts.iter().all(ok)).then_some(parts)
}

fn lookup_path<'a>(
    row: &'a BTreeMap<String, Value>,
    path: &[&str],
) -> Result<Option<&'a Value>, ()> {
    let Some((_, mut current)) = row.iter().find(|(k, _)| k.eq_ignore_ascii_case(path[0])) else {
        return Ok(None);
    };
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

fn scalar_string(value: &Value) -> Option<String> {
    const LIMIT: u64 = 1_000_000_000_000_000;
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Null => Some(String::new()),
        Value::Number(n) if n.is_i64() => n.as_i64().filter(|i| i.unsigned_abs() < LIMIT).map(|i| i.to_string()),
        Value::Number(n) if n.is_u64() => n.as_u64().filter(|&u| u < LIMIT).map(|u| u.to_string()),
        Value::Number(n) => {
            let f = n.as_f64().filter(|f| f.is_finite())?;
            if f == 0.0 {
                Some("0".into())
            } else if f.fract() == 0.0 && f.abs() < 1e15 {
                Some(format!("{f:.0}"))
            } else if (1e-4..1e15).contains(&f.abs()) {
                let s = format!("{f}");
                let d = s.trim_start_matches(['-', '0', '.']).bytes().filter(u8::is_ascii_digit).count();
                (!s.contains(['e', 'E']) && d <= 14).then_some(s)
            } else {
                None
            }
        }
        _ => None,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
