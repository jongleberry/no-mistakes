use super::{matrix_entry_pairs, Expansion, Row, RowBudget, MAX_MATRIX_ROWS};
use super::comparison::{ComparisonBudget, Match};
use crate::codebase::rules::github_actions_runner_policy::matrix::{LookupBudget, MAX_LOOKUP_WORK};
use serde_yaml::Value;
use std::{collections::BTreeSet, sync::Arc};

mod projection;

pub(super) use self::projection::last_referenced_overlay;
use self::projection::{changes_referenced_path, complete_projection};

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
    let last_relevant = last_referenced_overlay(items, referenced_paths, &mut lookups)?;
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
            // A later include can overwrite runner properties on a merged original.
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
    let mut mask = uncertain_roots.iter();
    rows.retain(|_| mask.next().is_some_and(BTreeSet::is_empty));
    rows.extend(appended);
    Ok(())
}
