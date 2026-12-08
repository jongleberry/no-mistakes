use super::comparison::{ComparisonBudget, Match};
use super::{matrix_entry_pairs, Expansion, Pairs, Row, RowBudget, MAX_MATRIX_ROWS};
use serde_yaml::{Mapping, Value};
use std::{collections::BTreeMap, sync::Arc};

const MAX_MATRIX_WORK: usize = (MAX_MATRIX_ROWS + 1) * 64;
const MAX_MATRIX_AXES: usize = 256;

#[derive(Debug, Default)]
pub(super) struct BaseRows<'a> {
    pub(super) had_product: bool,
    pub(super) limit_exhausted: bool,
    pub(super) definite: Expansion<'a>,
    pub(super) possible: Vec<Row<'a>>,
}

struct Exclusion<'a> {
    ready_at: usize,
    pairs: Pairs<'a>,
}

pub(super) fn base_matrix_rows<'a>(
    matrix: &'a Mapping,
    budget: &mut RowBudget,
    comparisons: &mut ComparisonBudget,
) -> Result<BaseRows<'a>, String> {
    let mut axes = Vec::new();
    let mut assignment_depth = BTreeMap::new();
    for (key, value) in matrix {
        let Some(name) = crate::runner_policy::workflow_yaml::key_as_str(key) else {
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
        let key = budget.key(name, None)?;
        assignment_depth.insert(Arc::clone(&key), axes.len() + 1);
        axes.push((key, items.as_slice()));
    }
    let mut work = MAX_MATRIX_WORK;
    let mut exclusions =
        static_exclusions(matrix.get("exclude"), &assignment_depth, &mut work, budget)?;
    exclusions.sort_by_key(|entry| entry.ready_at);
    if axes.is_empty() || axes.iter().any(|(_, choices)| choices.is_empty()) {
        return Ok(BaseRows::default());
    }
    let mut traversal = Traversal {
        axes,
        exclusions,
        work,
        base: BaseRows {
            had_product: true,
            ..BaseRows::default()
        },
        budget,
        comparisons,
    };
    traversal.collect(0, 0, None, &mut Row::new())?;
    Ok(traversal.base)
}

fn static_exclusions<'a>(
    exclude: Option<&'a Value>,
    assignment_depth: &BTreeMap<Arc<str>, usize>,
    work: &mut usize,
    budget: &mut RowBudget,
) -> Result<Vec<Exclusion<'a>>, String> {
    let Some(exclude) = exclude else {
        return Ok(Vec::new());
    };
    let items = exclude
        .as_sequence()
        .ok_or("`strategy.matrix.exclude` is not a static sequence")?;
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
    base: BaseRows<'a>,
    budget: &'budget mut RowBudget,
    comparisons: &'budget mut ComparisonBudget,
}

impl<'a> Traversal<'a, '_> {
    fn record_limit_exhausted(&mut self, reason: String) {
        self.base.limit_exhausted = true;
        self.base.definite.reason = Some(match self.base.definite.reason.take() {
            Some(previous) => format!("{previous}; {reason}"),
            None => reason,
        });
    }

    fn collect(
        &mut self,
        depth: usize,
        mut first_pending: usize,
        mut uncertain: Option<&'static str>,
        assigned: &mut Row<'a>,
    ) -> Result<(), String> {
        if let Err(reason) = consume_work(&mut self.work, 1) {
            self.record_limit_exhausted(reason);
            return Ok(());
        }
        for exclusion in &self.exclusions[first_pending..] {
            if exclusion.ready_at > depth {
                break;
            }
            if let Err(reason) = consume_work(&mut self.work, exclusion.pairs.len().max(1)) {
                self.record_limit_exhausted(reason);
                return Ok(());
            }
            match self.comparisons.entry(assigned, &exclusion.pairs, false) {
                Ok(Match::Yes) => return Ok(()),
                Ok(Match::No) => {}
                Ok(Match::Uncertain(reason)) => {
                    uncertain.get_or_insert(reason);
                }
                Err(reason) => {
                    self.record_limit_exhausted(reason);
                    return Ok(());
                }
            }
            first_pending += 1;
        }
        let Some((key, choices)) = self.axes.get(depth) else {
            if self.base.definite.rows.len() + self.base.possible.len() == MAX_MATRIX_ROWS {
                return Err("`strategy.matrix` exceeds static expansion limit".into());
            }
            self.budget.entries(assigned.len())?;
            if let Some(reason) = uncertain {
                self.base
                    .definite
                    .reason
                    .get_or_insert_with(|| format!("`strategy.matrix.exclude` compares {reason}"));
                self.base.possible.push(assigned.clone());
            } else {
                self.base.definite.rows.push(assigned.clone());
            }
            return Ok(());
        };
        let key = Arc::clone(key);
        let choices = *choices;
        let previous = assigned.remove(&key);
        for choice in choices {
            assigned.insert(Arc::clone(&key), choice);
            self.collect(depth + 1, first_pending, uncertain, assigned)?;
            if self.base.limit_exhausted {
                break;
            }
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
    *work = work
        .checked_sub(cost)
        .ok_or("`strategy.matrix` exceeds static expansion work limit")?;
    Ok(())
}

#[cfg(test)]
mod tests;
