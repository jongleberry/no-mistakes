use super::super::Segment;
use crate::codebase::rules::github_actions_runner_policy::matrix_expand::Row;
use serde_yaml::Value;

pub(in crate::codebase::rules::github_actions_runner_policy) const MAX_LOOKUP_WORK: usize = 4 * 1024 * 1024;

#[derive(Default)]
pub(in crate::codebase::rules::github_actions_runner_policy) struct LookupBudget {
    remaining: usize,
}

impl LookupBudget {
    pub(in crate::codebase::rules::github_actions_runner_policy) fn with_limit(remaining: usize) -> Self {
        Self { remaining }
    }

    pub(in crate::codebase::rules::github_actions_runner_policy) fn examine(
        &mut self,
        cost: usize,
    ) -> Result<(), LookupError> {
        self.remaining = self.remaining.checked_sub(cost).ok_or(LookupError::BudgetExceeded)?;
        Ok(())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::codebase::rules::github_actions_runner_policy) enum LookupError {
    Unresolved,
    BudgetExceeded,
}

pub(super) fn lookup_path<'a>(
    row: &Row<'a>,
    path: &[&str],
    budget: &mut LookupBudget,
) -> Result<Option<&'a Value>, LookupError> {
    let Some(first) = path.first() else { return Ok(None) };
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

pub(in crate::codebase::rules::github_actions_runner_policy) fn lookup_value_path<'a>(
    root: &'a Value,
    path: &[&str],
    budget: &mut LookupBudget,
) -> Result<Option<&'a Value>, LookupError> {
    budget.examine(1)?;
    lookup_nested(root, path, budget)
}

fn lookup_nested<'a>(
    mut current: &'a Value,
    path: &[&str],
    budget: &mut LookupBudget,
) -> Result<Option<&'a Value>, LookupError> {
    for key in path {
        if let Some(text) = current.as_str() {
            budget.examine(text.len().saturating_add(1))?;
            if text.contains("${{") { return Err(LookupError::Unresolved); }
        }
        let Some(map) = current.as_mapping() else { return Ok(None) };
        if map.contains_key("<<") { return Err(LookupError::Unresolved); }
        let mut found = None;
        for (candidate, value) in map {
            budget.examine(candidate.as_str().map_or(1, |name| name.len().saturating_add(1)))?;
            if candidate.as_str().is_some_and(|name| name.eq_ignore_ascii_case(key)) {
                found = Some(value);
                break;
            }
        }
        let Some(value) = found else { return Ok(None) };
        current = value;
    }
    Ok(Some(current))
}

pub(in crate::codebase::rules::github_actions_runner_policy) fn has_array_value(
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
