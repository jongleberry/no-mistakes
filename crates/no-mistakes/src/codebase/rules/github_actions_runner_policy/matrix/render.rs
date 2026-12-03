use super::{lookup_path, RunsOn, Segment};
use crate::codebase::rules::github_actions_runner_policy::matrix_expand::Expansion;
use serde_yaml::Value;
use std::{borrow::Cow, collections::BTreeSet};

const MAX_RENDERED_BYTES: usize = 1024 * 1024;

pub(super) fn render_rows(expanded: Expansion<'_>, segments: &[Segment<'_>]) -> RunsOn {
    let mut labels = BTreeSet::new();
    let mut unresolved = expanded.reason;
    let mut bytes_left = MAX_RENDERED_BYTES;
    for row in &expanded.rows {
        let mut rendered = String::new();
        let mut row_unresolved = false;
        for segment in segments {
            match segment {
                Segment::Literal(text) => {
                    row_unresolved |= !append(text, &mut rendered, &mut bytes_left, &mut unresolved);
                }
                Segment::MatrixPath(path) => match lookup_path(row, path) {
                    Ok(Some(Value::Sequence(_))) => return RunsOn::Array,
                    Ok(Some(value)) => match scalar_string(value) {
                        Some(text) if !text.contains("${{") => {
                            row_unresolved |= !append(&text, &mut rendered, &mut bytes_left, &mut unresolved);
                        }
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
        rendered.truncate(rendered.trim_end().len());
        rendered.drain(..rendered.len() - rendered.trim_start().len());
        labels.insert(rendered);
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

fn append(text: &str, output: &mut String, bytes_left: &mut usize, reason: &mut Option<String>) -> bool {
    let Some(left) = bytes_left.checked_sub(text.len()) else {
        reason.get_or_insert_with(|| "`runs-on` exceeds its matrix label byte budget".into());
        return false;
    };
    *bytes_left = left;
    output.push_str(text);
    true
}

fn scalar_string(value: &Value) -> Option<Cow<'_, str>> {
    const LIMIT: u64 = 1_000_000_000_000_000;
    match value {
        Value::String(s) => Some(Cow::Borrowed(s)),
        Value::Bool(b) => Some(if *b { "true" } else { "false" }.into()),
        Value::Null => Some("".into()),
        Value::Number(n) if n.is_i64() => n.as_i64().filter(|i| i.unsigned_abs() < LIMIT).map(|i| i.to_string().into()),
        Value::Number(n) if n.is_u64() => n.as_u64().filter(|&u| u < LIMIT).map(|u| u.to_string().into()),
        Value::Number(n) => {
            let f = n.as_f64().filter(|f| f.is_finite())?;
            if f == 0.0 {
                Some("0".into())
            } else if f.fract() == 0.0 && f.abs() < 1e15 {
                Some(format!("{f:.0}").into())
            } else if (1e-4..1e15).contains(&f.abs()) {
                let s = format!("{f}");
                let d = s.trim_start_matches(['-', '0', '.']).bytes().filter(u8::is_ascii_digit).count();
                (!s.contains(['e', 'E']) && d <= 14).then_some(s.into())
            } else {
                None
            }
        }
        _ => None,
    }
}
