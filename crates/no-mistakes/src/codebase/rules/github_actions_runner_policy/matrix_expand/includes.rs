use super::{matrix_entry_pairs, Expansion, Pairs, Row, RowBudget, MAX_MATRIX_ROWS};
use super::comparison::{ComparisonBudget, Match};
use crate::codebase::rules::github_actions_runner_policy::matrix::{
    lookup_value_path, scalar_string, LookupBudget, LookupError, MAX_LOOKUP_WORK,
};
use serde_yaml::Value;
use std::{borrow::Cow, collections::BTreeSet, sync::Arc};

pub(super) fn apply_includes<'a>(
    expanded: &mut Expansion<'a>,
    possible: &[Row<'a>],
    include: Option<&'a Value>,
    referenced_paths: &[&[&str]],
    budget: &mut RowBudget,
    comparisons: &mut ComparisonBudget,
) -> Result<(), String> {
    let Some(include) = include else {
        return Ok(());
    };
    let items = include.as_sequence().ok_or("`strategy.matrix.include` is not a static sequence")?;
    let rows = &mut expanded.rows;
    for row in rows.iter() {
        budget.entries(row.len())?;
    }
    let originals = rows.clone();
    let mut uncertain_roots = vec![BTreeSet::new(); originals.len()];
    let mut appended = Vec::new();
    let mut lookups = LookupBudget::with_limit(MAX_LOOKUP_WORK);
    for (index, item) in items.iter().enumerate() {
        let pairs = matrix_entry_pairs(item, "include", budget)?;
        let mut might_match = false;
        let mut definitely_matches = false;
        for ((orig, row), uncertain) in originals.iter().zip(rows.iter_mut()).zip(&mut uncertain_roots) {
            match comparisons.entry(orig, &pairs, true)? {
                Match::Yes => {
                    might_match = true;
                    definitely_matches = true;
                    budget.entries(pairs.len())?;
                    for (key, value) in &pairs {
                        uncertain.remove(key);
                        row.insert(Arc::clone(key), *value);
                    }
                }
                Match::No => {}
                Match::Uncertain(reason) => {
                    might_match = true;
                    expanded.reason.get_or_insert_with(|| format!("`strategy.matrix.include` compares {reason}"));
                    for (key, value) in &pairs {
                        if !uncertain.contains(key)
                            && changes_referenced_path(key, row.get(key).copied(), value, referenced_paths, &mut lookups, comparisons)?
                        {
                            budget.entries(1)?;
                            uncertain.insert(Arc::clone(key));
                        }
                    }
                }
            }
        }
        if !might_match {
            for row in possible {
                if !matches!(comparisons.entry(row, &pairs, true)?, Match::No) {
                    might_match = true;
                    break;
                }
            }
        }
        if might_match {
            // Later includes can overwrite a merged row, while a standalone row is final.
            if !definitely_matches && index + 1 == items.len() {
                if let Some(row) = complete_projection(&pairs, referenced_paths, &mut lookups, budget)? {
                    appended.push(row);
                }
            }
            continue;
        }
        if rows.len() + possible.len() + appended.len() >= MAX_MATRIX_ROWS {
            return Err("`strategy.matrix` exceeds static expansion limit".into());
        }
        budget.entries(pairs.len())?;
        appended.push(pairs.into_iter().collect());
    }
    let mut mask = uncertain_roots.iter();
    rows.retain(|_| mask.next().is_some_and(BTreeSet::is_empty));
    rows.extend(appended);
    Ok(())
}

fn changes_referenced_path(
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
        let Some((root, nested)) = path.split_first() else { continue };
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

const LOOKUP_LIMIT: &str = "`strategy.matrix.include` exceeds matrix property lookup work limit";

fn examine(lookups: &mut LookupBudget, cost: usize) -> Result<(), String> {
    lookups.examine(cost).map_err(|_| LOOKUP_LIMIT.into())
}

fn complete_projection<'a>(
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
        let Some((root, nested)) = path.split_first() else { return Ok(None) };
        let mut selected = None;
        for (key, value) in pairs.iter().rev() {
            examine(lookups, key.len().saturating_add(1))?;
            if root.eq_ignore_ascii_case(key) {
                selected = Some((key, *value));
                break;
            }
        }
        let Some((key, value)) = selected else { return Ok(None) };
        let projected = match lookup_value_path(value, nested, lookups) {
            Ok(Some(projected)) => projected,
            Ok(None) | Err(LookupError::Unresolved) => return Ok(None),
            Err(LookupError::BudgetExceeded) => return Err(LOOKUP_LIMIT.into()),
        };
        if !matches!(projected, Value::Sequence(_)) && terminal_text(Some(projected), lookups)?.is_none() {
            return Ok(None);
        }
        if !row.contains_key(key) {
            budget.entries(1)?;
            row.insert(Arc::clone(key), value);
        }
    }
    Ok(Some(row))
}

fn terminal_text<'a>(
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

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
