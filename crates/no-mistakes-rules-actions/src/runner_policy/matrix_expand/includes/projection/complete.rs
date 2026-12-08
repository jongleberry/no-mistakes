use super::changes_referenced_path;
use crate::runner_policy::matrix::{lookup_value_path, scalar_string, LookupBudget, LookupError};
use crate::runner_policy::matrix_expand::{comparison::ComparisonBudget, Pairs, Row, RowBudget};
use serde_yaml::Value;
use std::{borrow::Cow, sync::Arc};

pub(super) const LOOKUP_LIMIT: &str =
    "`strategy.matrix.include` exceeds matrix property lookup work limit";

pub(super) fn examine(lookups: &mut LookupBudget, cost: usize) -> Result<(), String> {
    lookups.examine(cost).map_err(|_| LOOKUP_LIMIT.into())
}

pub(in crate::runner_policy::matrix_expand) fn uncertain_matches_preserve_projection(
    projected: &Row<'_>,
    uncertain_matches: &[&Row<'_>],
    paths: &[&[&str]],
    lookups: &mut LookupBudget,
    comparisons: &mut ComparisonBudget,
) -> Result<bool, String> {
    for (key, value) in projected {
        for matched in uncertain_matches {
            if let Some(existing) = matched.get(key) {
                if changes_referenced_path(key, Some(existing), value, paths, lookups, comparisons)?
                {
                    return Ok(false);
                }
            }
        }
    }
    Ok(true)
}

pub(in crate::runner_policy::matrix_expand) fn complete_projection<'a>(
    pairs: &Pairs<'a>,
    paths: &[&[&str]],
    lookups: &mut LookupBudget,
    budget: &mut RowBudget,
) -> Result<Option<Row<'a>>, String> {
    if paths.is_empty() {
        return Ok(None);
    }
    let mut row = Row::new();
    for path in paths {
        let Some((root, nested)) = path.split_first() else {
            return Ok(None);
        };
        let mut selected = None;
        for (key, value) in pairs.iter().rev() {
            examine(lookups, key.len().saturating_add(1))?;
            if root.eq_ignore_ascii_case(key) {
                selected = Some((key, *value));
                break;
            }
        }
        let Some((key, value)) = selected else {
            return Ok(None);
        };
        let projected = match lookup_value_path(value, nested, lookups) {
            Ok(Some(projected)) => projected,
            Ok(None) | Err(LookupError::Unresolved) => return Ok(None),
            Err(LookupError::BudgetExceeded) => return Err(LOOKUP_LIMIT.into()),
        };
        if !matches!(projected, Value::Sequence(_))
            && terminal_text(Some(projected), lookups)?.is_none()
        {
            return Ok(None);
        }
        if !row.contains_key(key) {
            budget.entries(1)?;
            row.insert(Arc::clone(key), value);
        }
    }
    Ok(Some(row))
}

pub(super) fn terminal_text<'a>(
    value: Option<&'a Value>,
    lookups: &mut LookupBudget,
) -> Result<Option<Cow<'a, str>>, String> {
    let text = match value {
        Some(value) => scalar_string(value),
        None => Some(Cow::Borrowed("")),
    };
    if let Some(text) = text {
        examine(lookups, text.len().saturating_add(1))?;
        return Ok((!text.contains("${{")).then_some(text));
    }
    Ok(None)
}
