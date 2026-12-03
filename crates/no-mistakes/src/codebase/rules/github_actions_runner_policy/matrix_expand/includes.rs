use super::{matrix_entry_pairs, Expansion, Row, RowBudget, MAX_MATRIX_ROWS};
use super::comparison::{ComparisonBudget, Match};
use serde_yaml::Value;
use std::{collections::BTreeSet, sync::Arc};

pub(super) fn apply_includes<'a>(
    expanded: &mut Expansion<'a>,
    possible: &[Row<'a>],
    include: Option<&'a Value>,
    referenced_roots: &[&str],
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
    for item in items {
        let pairs = matrix_entry_pairs(item, "include", budget)?;
        let mut might_match = false;
        for ((orig, row), uncertain) in originals.iter().zip(rows.iter_mut()).zip(&mut uncertain_roots) {
            match comparisons.entry(orig, &pairs, true)? {
                Match::Yes => {
                    might_match = true;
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
                        let referenced = referenced_roots.is_empty()
                            || referenced_roots.iter().any(|root| root.eq_ignore_ascii_case(key));
                        if referenced && !uncertain.contains(key) && !comparisons.same_value(row.get(key), value)? {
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
