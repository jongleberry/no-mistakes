use super::{entry_matches_row, matrix_entry_pairs, Expansion, Pairs, Row, RowBudget, MAX_MATRIX_ROWS};
use serde_yaml::{Mapping, Value};
use std::{collections::BTreeMap, sync::Arc};

const MAX_MATRIX_WORK: usize = (MAX_MATRIX_ROWS + 1) * 64;
const MAX_MATRIX_AXES: usize = 256;

struct Exclusion<'a> {
    ready_at: usize,
    pairs: Pairs<'a>,
}

pub(super) fn base_matrix_rows<'a>(
    matrix: &'a Mapping,
    budget: &mut RowBudget,
) -> Result<Expansion<'a>, String> {
    let mut axes = Vec::new();
    let mut assignment_depth = BTreeMap::new();
    for (key, value) in matrix {
        let Some(name) = key.as_str() else {
            return Err("`strategy.matrix` has a non-string key".into());
        };
        if matches!(name, "include" | "exclude") {
            continue;
        }
        let Some(items) = value.as_sequence() else {
            return Err(format!("`strategy.matrix.{name}` is not a static sequence"));
        };
        if axes.len() == MAX_MATRIX_AXES {
            return Err("`strategy.matrix` exceeds static expansion axis limit".into());
        }
        let key = budget.key(name)?;
        assignment_depth.insert(Arc::clone(&key), axes.len() + 1);
        axes.push((key, items.as_slice()));
    }
    let mut work = MAX_MATRIX_WORK;
    let exclusions = static_exclusions(matrix.get("exclude"), &assignment_depth, &mut work, budget)?;
    if axes.is_empty() || axes.iter().any(|(_, choices)| choices.is_empty()) {
        return Ok(Expansion::default());
    }
    let mut traversal = Traversal {
        axes,
        exclusions,
        work,
        expanded: Expansion::default(),
        budget,
    };
    traversal.collect(0, 0, &mut Row::new())?;
    Ok(traversal.expanded)
}

fn static_exclusions<'a>(
    exclude: Option<&'a Value>,
    assignment_depth: &BTreeMap<Arc<str>, usize>,
    work: &mut usize,
    budget: &mut RowBudget,
) -> Result<Vec<Exclusion<'a>>, String> {
    let Some(exclude) = exclude else { return Ok(Vec::new()) };
    let items = exclude.as_sequence().ok_or("`strategy.matrix.exclude` is not a static sequence")?;
    let mut exclusions = Vec::new();
    for entry in items {
        let pairs = matrix_entry_pairs(entry, "exclude", budget)?;
        consume_work(work, pairs.len().max(1))?;
        let ready_at = pairs.iter().try_fold(0, |depth, (key, _)| {
            assignment_depth.get(key).map(|&end| depth.max(end))
        });
        if let Some(ready_at) = ready_at {
            exclusions.push(Exclusion { ready_at, pairs });
        }
    }
    Ok(exclusions)
}

struct Traversal<'a, 'budget> {
    axes: Vec<(Arc<str>, &'a [Value])>,
    exclusions: Vec<Exclusion<'a>>,
    work: usize,
    expanded: Expansion<'a>,
    budget: &'budget mut RowBudget,
}

impl<'a> Traversal<'a, '_> {
    fn collect(&mut self, depth: usize, mut first_pending: usize, assigned: &mut Row<'a>) -> Result<(), String> {
        consume_work(&mut self.work, 1)?;
        for exclusion in &self.exclusions[first_pending..] {
            // Keep earlier exclusions first, including ones that could be unanalyzable.
            if exclusion.ready_at > depth {
                break;
            }
            consume_work(&mut self.work, exclusion.pairs.len().max(1))?;
            match entry_matches_row(assigned, &exclusion.pairs, false) {
                Ok(true) => return Ok(()),
                Ok(false) => {}
                Err(reason) => {
                    self.expanded.reason.get_or_insert(reason);
                    return Ok(());
                }
            }
            first_pending += 1;
        }
        let Some((key, choices)) = self.axes.get(depth) else {
            if self.expanded.rows.len() == MAX_MATRIX_ROWS {
                return Err("`strategy.matrix` exceeds static expansion limit".into());
            }
            self.budget.entries(assigned.len())?;
            self.expanded.rows.push(assigned.clone());
            return Ok(());
        };
        let key = Arc::clone(key);
        let choices = *choices;
        let previous = assigned.remove(&key);
        for choice in choices {
            assigned.insert(Arc::clone(&key), choice);
            self.collect(depth + 1, first_pending, assigned)?;
        }
        if let Some(previous) = previous {
            assigned.insert(key, previous);
        } else {
            assigned.remove(&key);
        }
        Ok(())
    }
}

fn consume_work(work: &mut usize, cost: usize) -> Result<(), String> {
    *work = work.checked_sub(cost).ok_or("`strategy.matrix` exceeds static expansion work limit")?;
    Ok(())
}
