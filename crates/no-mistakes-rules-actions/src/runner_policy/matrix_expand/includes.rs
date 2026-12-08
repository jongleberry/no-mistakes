use super::comparison::{ComparisonBudget, Match};
use super::{matrix_entry_pairs, Expansion, Row, RowBudget, MAX_MATRIX_ROWS};
use crate::runner_policy::matrix::{LookupBudget, MAX_LOOKUP_WORK};
use serde_yaml::Value;
use std::{collections::BTreeSet, sync::Arc};

mod projection;
mod retention;

use self::projection::{
    changes_referenced_path, complete_projection, last_referenced_overlay, retain_verified_rows,
    uncertain_matches_preserve_projection,
};
pub(super) use self::retention::retain_after_base_limit;
use self::retention::retain_original_runners;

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
    let mut dynamic_item = false;
    let mut completed_rows = 0;
    let mut uncertain_roots = Vec::new();
    let mut appended = Vec::new();
    let mut originals = Vec::new();
    let result: Result<(), String> = (|| {
        for row in rows.iter() {
            budget.entries(row.len())?;
        }
        originals.clone_from(rows);
        uncertain_roots.resize_with(originals.len(), BTreeSet::new);
        for (index, item) in items.iter().enumerate() {
            if last_relevant.is_some_and(|last| index > last) {
                relevant_pending = false;
            }
            final_overlay = Some(index) == last_relevant;
            if final_overlay {
                completed_rows = 0;
            }
            if item.as_str().is_some_and(|text| text.contains("${{")) {
                dynamic_item = true;
                return Err("`strategy.matrix.include` contains a non-mapping entry".into());
            }
            let pairs = matrix_entry_pairs(item, "include", budget)?;
            let mut might_match = false;
            let mut definitely_matches = false;
            let mut uncertain_matches = Vec::new();
            for ((orig, row), uncertain) in originals
                .iter()
                .zip(rows.iter_mut())
                .zip(&mut uncertain_roots)
            {
                match comparisons.entry(orig, &pairs, true)? {
                    Match::Yes => {
                        might_match = true;
                        definitely_matches = true;
                        budget.entries(pairs.len())?;
                        for (key, value) in pairs.iter().filter(|(key, _)| !orig.contains_key(key))
                        {
                            uncertain.remove(key);
                            row.insert(Arc::clone(key), *value);
                        }
                    }
                    Match::No => {}
                    Match::Uncertain(reason) => {
                        might_match = true;
                        uncertain_matches.push(orig);
                        expanded.reason.get_or_insert_with(|| {
                            format!("`strategy.matrix.include` compares {reason}")
                        });
                        for (key, value) in pairs.iter().filter(|(key, _)| !orig.contains_key(key))
                        {
                            if !uncertain.contains(key)
                                && changes_referenced_path(
                                    key,
                                    row.get(key).copied(),
                                    value,
                                    referenced_paths,
                                    &mut lookups,
                                    comparisons,
                                )?
                            {
                                budget.entries(1)?;
                                uncertain.insert(Arc::clone(key));
                            }
                        }
                    }
                }
                completed_rows += 1;
            }
            if !definitely_matches && (!might_match || final_overlay) {
                for row in possible {
                    if !matches!(comparisons.entry(row, &pairs, true)?, Match::No) {
                        might_match = true;
                        uncertain_matches.push(row);
                        if !final_overlay {
                            break;
                        }
                    }
                }
            }
            if might_match {
                if !definitely_matches && final_overlay {
                    if let Some(row) =
                        complete_projection(&pairs, referenced_paths, &mut lookups, budget)?
                    {
                        if uncertain_matches_preserve_projection(
                            &row,
                            &uncertain_matches,
                            referenced_paths,
                            &mut lookups,
                            comparisons,
                        )? {
                            appended.push(row);
                        }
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
    let completed = if result.is_err() && relevant_pending {
        if final_overlay {
            completed_rows
        } else {
            0
        }
    } else {
        rows.len()
    };
    let immutable_paths = if dynamic_item
        || result.as_ref().err().is_some_and(|reason| {
            matches!(
                reason.as_str(),
                "`strategy.matrix` exceeds its row byte budget"
                    | "`strategy.matrix` exceeds static comparison work limit"
                    | "`strategy.matrix` exceeds static expansion limit"
                    | "`strategy.matrix.include` exceeds matrix property lookup work limit"
            )
        }) {
        referenced_paths
    } else {
        &[]
    };
    retain_verified_rows(
        rows,
        &originals,
        &uncertain_roots,
        immutable_paths,
        completed,
    );
    // An appended combination never receives a later include overlay.
    rows.extend(appended);
    result
}

#[cfg(test)]
mod tests;
