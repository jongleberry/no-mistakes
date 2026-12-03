use super::{RunsOn, Segment};
use crate::codebase::rules::github_actions_runner_policy::matrix_expand::Expansion;
use crate::codebase::rules::github_actions_runner_policy::matrix_expand::Row;
use serde_yaml::Value;
use std::collections::BTreeSet;

#[path = "render_scalar.rs"]
mod scalar;
use scalar::scalar_string;

const MAX_RENDERED_BYTES: usize = 1024 * 1024;
const MAX_LOOKUP_WORK: usize = 1024 * 1024;

#[derive(Default)]
pub(super) struct LookupBudget {
    remaining: usize,
}

impl LookupBudget {
    pub(super) fn with_limit(remaining: usize) -> Self {
        Self { remaining }
    }

    fn examine(&mut self, cost: usize) -> Result<(), LookupError> {
        self.remaining = self.remaining.checked_sub(cost).ok_or(LookupError::BudgetExceeded)?;
        Ok(())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum LookupError {
    Unresolved,
    BudgetExceeded,
}

pub(super) fn render_rows(expanded: Expansion<'_>, segments: &[Segment<'_>]) -> RunsOn {
    render_rows_with_budgets(expanded, segments, MAX_RENDERED_BYTES, MAX_LOOKUP_WORK)
}

pub(super) fn render_rows_with_budgets(
    expanded: Expansion<'_>,
    segments: &[Segment<'_>],
    rendered_byte_limit: usize,
    lookup_work_limit: usize,
) -> RunsOn {
    let mut labels = BTreeSet::new();
    let mut unresolved = expanded.reason;
    let mut bytes_left = rendered_byte_limit;
    let mut lookup_budget = LookupBudget::with_limit(lookup_work_limit);
    let mut lookup_exhausted = false;
    for row in &expanded.rows {
        if lookup_exhausted {
            break;
        }
        let mut rendered = String::new();
        let mut row_unresolved = false;
        for segment in segments {
            match segment {
                Segment::Literal(text) => {
                    row_unresolved |= !append(text, &mut rendered, &mut bytes_left, &mut unresolved);
                }
                Segment::MatrixPath(path) => match lookup_path(row, path, &mut lookup_budget) {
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
                    Err(LookupError::Unresolved) => {
                        let msg = format!("matrix object for `matrix.{}` cannot be resolved statically", path.join("."));
                        unresolved.get_or_insert(msg);
                        row_unresolved = true;
                    }
                    Err(LookupError::BudgetExceeded) => {
                        unresolved.get_or_insert_with(|| "matrix property lookup exceeds its work budget".into());
                        lookup_exhausted = true;
                        row_unresolved = true;
                        break;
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

pub(super) fn lookup_path<'a>(
    row: &Row<'a>,
    path: &[&str],
    budget: &mut LookupBudget,
) -> Result<Option<&'a Value>, LookupError> {
    let Some(first) = path.first() else {
        return Ok(None);
    };
    let mut current = None;
    for (key, value) in row {
        budget.examine(key.len().saturating_add(1))?;
        if key.eq_ignore_ascii_case(first) {
            current = Some(*value);
            break;
        }
    }
    let Some(current) = current else { return Ok(None) };
    lookup_nested(current, &path[1..], budget)
}

fn lookup_nested<'a>(
    mut current: &'a Value,
    path: &[&str],
    budget: &mut LookupBudget,
) -> Result<Option<&'a Value>, LookupError> {
    for key in path {
        if let Some(text) = current.as_str() {
            budget.examine(text.len().saturating_add(1))?;
            if text.contains("${{") {
                return Err(LookupError::Unresolved);
            }
        }
        let Some(map) = current.as_mapping() else {
            return Ok(None);
        };
        if map.contains_key("<<") {
            return Err(LookupError::Unresolved);
        }
        let mut found = None;
        for (candidate, value) in map {
            budget.examine(candidate.as_str().map_or(1, |name| name.len().saturating_add(1)))?;
            if candidate.as_str().is_some_and(|name| name.eq_ignore_ascii_case(key)) {
                found = Some(value);
                break;
            }
        }
        let Some(value) = found else {
            return Ok(None);
        };
        current = value;
    }
    Ok(Some(current))
}

pub(super) fn has_array_value(
    rows: &[Row<'_>],
    segments: &[Segment<'_>],
) -> Result<bool, LookupError> {
    let mut budget = LookupBudget::with_limit(MAX_LOOKUP_WORK);
    for row in rows {
        for segment in segments {
            if let Segment::MatrixPath(path) = segment {
                match lookup_path(row, path, &mut budget) {
                    Ok(Some(Value::Sequence(_))) => return Ok(true),
                    Err(LookupError::BudgetExceeded) => return Err(LookupError::BudgetExceeded),
                    Ok(_) | Err(LookupError::Unresolved) => {}
                }
            }
        }
    }
    Ok(false)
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

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "render_tests.rs"]
mod tests;
