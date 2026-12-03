use super::{matrix_entry_pairs, Expansion, Row, RowBudget, MAX_MATRIX_ROWS};
use super::comparison::{ComparisonBudget, Match};
use crate::codebase::rules::github_actions_runner_policy::matrix::{LookupBudget, MAX_LOOKUP_WORK};
use serde_yaml::Value;
use std::{collections::BTreeSet, sync::Arc};

mod projection;

use self::projection::{
    changes_referenced_path, complete_projection, conflicts_with_original_axis, last_referenced_overlay,
};

fn retain_original_runners(
    expanded: &mut Expansion<'_>,
    include: Option<&Value>,
    paths: &[&[&str]],
) {
    if include.and_then(Value::as_str).is_some_and(|text| text.contains("${{")) {
        let mut lookups = LookupBudget::with_limit(MAX_LOOKUP_WORK);
        expanded.rows.retain(|row| {
            !paths.is_empty() && paths.iter().all(|path| {
                let Some(root) = path.first() else { return false };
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
        });
    } else {
        expanded.rows.clear();
    }
}

pub(super) fn retain_after_comparison_limit(
    expanded: &mut Expansion<'_>,
    include: Option<&Value>,
    paths: &[&[&str]],
    budget: &mut RowBudget,
    comparisons: &mut ComparisonBudget,
) {
    let Some(include) = include else { return };
    if expanded.rows.is_empty() {
        return;
    }
    let Some(items) = include.as_sequence() else {
        retain_original_runners(expanded, Some(include), paths);
        return;
    };
    let mut lookups = LookupBudget::with_limit(MAX_LOOKUP_WORK);
    match last_referenced_overlay(items, paths, &mut lookups) {
        Ok(None) => return,
        Err(_) => {
            expanded.rows.clear();
            return;
        }
        Ok(Some(_)) => {}
    }
    for item in items {
        let Ok(pairs) = matrix_entry_pairs(item, "include", budget) else {
            expanded.rows.clear();
            return;
        };
        expanded.rows.retain(|row| {
            pairs.iter().all(|(key, value)| {
                row.contains_key(key) || matches!(
                    changes_referenced_path(
                        key,
                        row.get(key).copied(),
                        value,
                        paths,
                        &mut lookups,
                        comparisons,
                    ),
                    Ok(false)
                )
            }) || matches!(conflicts_with_original_axis(row, &pairs, &mut lookups), Ok(true))
        });
        if expanded.rows.is_empty() {
            return;
        }
    }
}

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
    let Some(items) = include.as_sequence() else {
        retain_original_runners(expanded, Some(include), referenced_paths);
        return Err("`strategy.matrix.include` is not a static sequence".into());
    };
    let mut lookups = LookupBudget::with_limit(MAX_LOOKUP_WORK);
    let last_relevant = match last_referenced_overlay(items, referenced_paths, &mut lookups) {
        Ok(last) => last,
        Err(reason) => {
            expanded.rows.clear();
            return Err(reason);
        }
    };
    let rows = &mut expanded.rows;
    let mut relevant_pending = last_relevant.is_some();
    let mut final_overlay = false;
    let mut completed_rows = 0;
    let mut uncertain_roots = Vec::new();
    let mut appended = Vec::new();
    let result = (|| {
        for row in rows.iter() {
            budget.entries(row.len())?;
        }
        let originals = rows.clone();
        uncertain_roots.resize_with(originals.len(), BTreeSet::new);
        for (index, item) in items.iter().enumerate() {
            if last_relevant.is_some_and(|last| index > last) {
                relevant_pending = false;
            }
            final_overlay = Some(index) == last_relevant;
            if final_overlay {
                completed_rows = 0;
            }
            let pairs = matrix_entry_pairs(item, "include", budget)?;
            let mut might_match = false;
            let mut definitely_matches = false;
            for ((orig, row), uncertain) in originals.iter().zip(rows.iter_mut()).zip(&mut uncertain_roots) {
                match comparisons.entry(orig, &pairs, true)? {
                    Match::Yes => {
                        might_match = true;
                        definitely_matches = true;
                        budget.entries(pairs.len())?;
                        for (key, value) in pairs.iter().filter(|(key, _)| !orig.contains_key(key)) {
                            uncertain.remove(key);
                            row.insert(Arc::clone(key), *value);
                        }
                    }
                    Match::No => {}
                    Match::Uncertain(reason) => {
                        might_match = true;
                        expanded.reason.get_or_insert_with(|| format!("`strategy.matrix.include` compares {reason}"));
                        for (key, value) in pairs.iter().filter(|(key, _)| !orig.contains_key(key)) {
                            if !uncertain.contains(key)
                                && changes_referenced_path(key, row.get(key).copied(), value, referenced_paths, &mut lookups, comparisons)?
                            {
                                budget.entries(1)?;
                                uncertain.insert(Arc::clone(key));
                            }
                        }
                    }
                }
                completed_rows += 1;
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
                if !definitely_matches && Some(index) == last_relevant {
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
        Ok(())
    })();
    if result.is_err() && relevant_pending {
        rows.truncate(if final_overlay { completed_rows } else { 0 });
    }
    if !uncertain_roots.is_empty() {
        let mut mask = uncertain_roots.iter();
        rows.retain(|_| mask.next().is_some_and(BTreeSet::is_empty));
    }
    // An appended combination never receives a later include overlay.
    rows.extend(appended);
    result
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
