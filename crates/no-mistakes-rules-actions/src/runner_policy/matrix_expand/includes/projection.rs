use super::super::comparison::static_axis_conflict;
use super::super::{Pairs, Row, RowBudget};
use super::ComparisonBudget;
use crate::runner_policy::matrix::{lookup_value_path, LookupBudget, LookupError, MAX_LOOKUP_WORK};
use serde_yaml::Value;
use std::{collections::BTreeSet, sync::Arc};

mod complete;
pub(in crate::runner_policy::matrix_expand) use complete::complete_projection;
use complete::{examine, terminal_text, uncertain_matches_preserve_projection, LOOKUP_LIMIT};

pub(in crate::runner_policy::matrix_expand) fn last_referenced_overlay(
    items: &[Value],
    paths: &[&[&str]],
    lookups: &mut LookupBudget,
) -> Result<Option<usize>, String> {
    if paths.is_empty() {
        return Ok(None);
    }
    for (index, item) in items.iter().enumerate().rev() {
        examine(lookups, 1)?;
        let Some(map) = item.as_mapping() else {
            return Ok(Some(index));
        };
        for key in map.keys() {
            if crate::runner_policy::workflow_yaml::is_literal_merge_like_key(key) {
                examine(lookups, 3)?;
                continue;
            }
            let Some(key) = key.as_str() else {
                return Ok(Some(index));
            };
            examine(lookups, key.len().saturating_add(1))?;
            if key == "<<" || key.contains("${{") {
                return Ok(Some(index));
            }
            for path in paths {
                examine(lookups, key.len().saturating_add(1))?;
                if path
                    .first()
                    .is_some_and(|root| root.eq_ignore_ascii_case(key))
                {
                    return Ok(Some(index));
                }
            }
        }
    }
    Ok(None)
}

pub(super) fn original_runner_roots(
    row: &Row<'_>,
    paths: &[&[&str]],
    lookups: &mut LookupBudget,
) -> bool {
    !paths.is_empty()
        && paths.iter().all(|path| {
            let Some(root) = path.first() else {
                return false;
            };
            for key in row.keys() {
                if lookups.examine(key.len().saturating_add(1)).is_err() {
                    return false;
                }
                if key.eq_ignore_ascii_case(root) {
                    return true;
                }
            }
            false
        })
}

pub(super) fn retain_verified_rows<'a>(
    rows: &mut Vec<Row<'a>>,
    originals: &[Row<'a>],
    uncertainty: &[BTreeSet<Arc<str>>],
    paths: &[&[&str]],
    completed: usize,
) {
    let mut index = 0;
    let mut lookups = LookupBudget::with_limit(MAX_LOOKUP_WORK);
    rows.retain(|row| {
        let original = originals.get(index).unwrap_or(row);
        let known = index < completed || original_runner_roots(original, paths, &mut lookups);
        let resolved = uncertainty.get(index).is_none_or(BTreeSet::is_empty);
        index += 1;
        known && resolved
    });
}

pub(super) fn conflicts_with_original_axis(
    row: &Row<'_>,
    pairs: &Pairs<'_>,
    lookups: &mut LookupBudget,
) -> Result<bool, LookupError> {
    for (key, value) in pairs {
        lookups.examine(key.len().saturating_add(1))?;
        if let Some(original) = row.get(key) {
            if static_axis_conflict(original, value, lookups)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

pub(super) fn changes_referenced_path(
    key: &str,
    before: Option<&Value>,
    after: &Value,
    paths: &[&[&str]],
    lookups: &mut LookupBudget,
    comparisons: &mut ComparisonBudget,
) -> Result<bool, String> {
    if paths.is_empty() {
        return Ok(!comparisons.same_value(before.as_ref(), after)?);
    }
    for path in paths {
        let Some((root, nested)) = path.split_first() else {
            continue;
        };
        examine(lookups, key.len().saturating_add(1))?;
        if !root.eq_ignore_ascii_case(key) {
            continue;
        }
        let before = before.map_or(Ok(None), |value| lookup_value_path(value, nested, lookups));
        let after = lookup_value_path(after, nested, lookups);
        match (before, after) {
            (Err(LookupError::BudgetExceeded), _) | (_, Err(LookupError::BudgetExceeded)) => {
                return Err(LOOKUP_LIMIT.into());
            }
            (Ok(Some(Value::Sequence(_))), Ok(Some(Value::Sequence(_)))) => {}
            (Ok(left), Ok(right)) => {
                let left = terminal_text(left, lookups)?;
                let right = terminal_text(right, lookups)?;
                if left.is_none() || left != right {
                    return Ok(true);
                }
            }
            _ => return Ok(true),
        }
    }
    Ok(false)
}

pub(super) fn mark_uncertain_overlay<'a>(
    (orig, row): (&Row<'a>, &Row<'a>),
    pairs: &Pairs<'a>,
    uncertain: &mut BTreeSet<Arc<str>>,
    paths: &[&[&str]],
    lookups: &mut LookupBudget,
    budget: &mut RowBudget,
    comparisons: &mut ComparisonBudget,
) -> Result<(), String> {
    for (key, value) in pairs.iter().filter(|(key, _)| !orig.contains_key(key)) {
        if !uncertain.contains(key)
            && changes_referenced_path(
                key,
                row.get(key).copied(),
                value,
                paths,
                lookups,
                comparisons,
            )?
        {
            budget.entries(1)?;
            uncertain.insert(Arc::clone(key));
        }
    }
    Ok(())
}

pub(super) fn project_uncertain_include<'a>(
    pairs: &Pairs<'a>,
    uncertain_matches: &[&Row<'a>],
    paths: &[&[&str]],
    lookups: &mut LookupBudget,
    budget: &mut RowBudget,
    comparisons: &mut ComparisonBudget,
) -> Result<Option<Row<'a>>, String> {
    let Some(row) = complete_projection(pairs, paths, lookups, budget)? else {
        return Ok(None);
    };
    Ok(
        uncertain_matches_preserve_projection(
            &row,
            uncertain_matches,
            paths,
            lookups,
            comparisons,
        )?
        .then_some(row),
    )
}

#[cfg(test)]
mod tests;
