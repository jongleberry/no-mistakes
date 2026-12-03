use super::{entry_matches_row, matrix_entry_pairs, MAX_MATRIX_ROWS};
use serde_yaml::{Mapping, Value};
use std::collections::BTreeMap;

const MAX_MATRIX_WORK: usize = (MAX_MATRIX_ROWS + 1) * 64;
const MAX_MATRIX_AXES: usize = 256;

type Row = BTreeMap<String, Value>;

struct Exclusion<'a> {
    ready_at: usize,
    pairs: Vec<(String, &'a Value)>,
}

pub(super) fn base_matrix_rows(matrix: &Mapping) -> Result<Vec<Row>, String> {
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
        let key = name.to_ascii_lowercase();
        assignment_depth.insert(key.clone(), axes.len() + 1);
        axes.push((key, items.as_slice()));
    }
    let mut work = MAX_MATRIX_WORK;
    let exclusions = static_exclusions(matrix.get("exclude"), &assignment_depth, &mut work)?;
    if axes.is_empty() || axes.iter().any(|(_, choices)| choices.is_empty()) {
        return Ok(Vec::new());
    }
    let mut traversal = Traversal {
        axes,
        exclusions,
        work,
        rows: Vec::new(),
    };
    traversal.collect(0, 0, &mut Row::new())?;
    Ok(traversal.rows)
}

fn static_exclusions<'a>(
    exclude: Option<&'a Value>,
    assignment_depth: &BTreeMap<String, usize>,
    work: &mut usize,
) -> Result<Vec<Exclusion<'a>>, String> {
    let Some(exclude) = exclude else { return Ok(Vec::new()) };
    let items = exclude.as_sequence().ok_or("`strategy.matrix.exclude` is not a static sequence")?;
    let mut exclusions = Vec::new();
    for entry in items {
        let pairs = matrix_entry_pairs(entry, "exclude")?;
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

struct Traversal<'a> {
    axes: Vec<(String, &'a [Value])>,
    exclusions: Vec<Exclusion<'a>>,
    work: usize,
    rows: Vec<Row>,
}

impl Traversal<'_> {
    fn collect(&mut self, depth: usize, mut first_pending: usize, assigned: &mut Row) -> Result<(), String> {
        consume_work(&mut self.work, 1)?;
        for exclusion in &self.exclusions[first_pending..] {
            // Keep earlier exclusions first, including ones that could be unanalyzable.
            if exclusion.ready_at > depth {
                break;
            }
            consume_work(&mut self.work, exclusion.pairs.len().max(1))?;
            if entry_matches_row(assigned, &exclusion.pairs, false)? {
                return Ok(());
            }
            first_pending += 1;
        }
        let Some((key, choices)) = self.axes.get(depth) else {
            if self.rows.len() == MAX_MATRIX_ROWS {
                return Err("`strategy.matrix` exceeds static expansion limit".into());
            }
            self.rows.push(assigned.clone());
            return Ok(());
        };
        let key = key.clone();
        let choices = *choices;
        let previous = assigned.remove(&key);
        for choice in choices {
            assigned.insert(key.clone(), choice.clone());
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
