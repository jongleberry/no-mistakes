use serde_yaml::{Mapping, Value};
use std::{collections::BTreeMap, sync::Arc};

use self::comparison::ComparisonBudget;
use self::enumeration::base_matrix_rows;
use self::includes::apply_includes;

mod comparison;
mod enumeration;
mod includes;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

const MAX_MATRIX_ROWS: usize = 512;
const MAX_ROW_BYTES: usize = 16 * 1024 * 1024;
const ROW_ENTRY_BYTES: usize = 64;

pub(super) type Row<'a> = BTreeMap<Arc<str>, &'a Value>;
type Pairs<'a> = Vec<(Arc<str>, &'a Value)>;

#[derive(Debug, Default)]
pub(super) struct Expansion<'a> {
    pub(super) rows: Vec<Row<'a>>,
    pub(super) reason: Option<String>,
}

struct RowBudget(usize);

impl RowBudget {
    fn reserve(&mut self, bytes: usize) -> Result<(), String> {
        self.0 = self.0.checked_sub(bytes).ok_or("`strategy.matrix` exceeds its row byte budget")?;
        Ok(())
    }

    fn key(&mut self, name: &str) -> Result<Arc<str>, String> {
        self.reserve(name.len().saturating_mul(2))?;
        Ok(Arc::from(name.to_ascii_lowercase()))
    }

    fn entries(&mut self, count: usize) -> Result<(), String> {
        self.reserve(count.saturating_mul(ROW_ENTRY_BYTES))
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub(super) fn expand_matrix(job: &Mapping) -> Result<Expansion<'_>, String> {
    expand_matrix_for_paths(job, &[])
}

pub(super) fn expand_matrix_for_paths<'a>(
    job: &'a Mapping,
    referenced_paths: &[&[&str]],
) -> Result<Expansion<'a>, String> {
    let matrix = checked_matrix(job)?;
    let mut budget = RowBudget(MAX_ROW_BYTES);
    let mut comparisons = ComparisonBudget::default();
    let base = base_matrix_rows(matrix, &mut budget, &mut comparisons)?;
    let mut expanded = base.definite;
    apply_includes(&mut expanded, &base.possible, matrix.get("include"), referenced_paths, &mut budget, &mut comparisons)?;
    (base.had_product || expanded.reason.is_some() || !expanded.rows.is_empty())
        .then_some(expanded)
        .ok_or_else(|| "`strategy.matrix` produces no combinations".into())
}

pub(super) fn literal_matrix_survives(job: &Mapping) -> Result<bool, String> {
    let declares_matrix = job.get("strategy").and_then(Value::as_mapping).is_some_and(|strategy| {
        strategy.contains_key("matrix") || strategy.contains_key("<<")
    });
    if !declares_matrix {
        return Ok(true);
    }
    let matrix = checked_matrix(job)?;
    let mut budget = RowBudget(MAX_ROW_BYTES);
    let base = base_matrix_rows(matrix, &mut budget, &mut ComparisonBudget::default())?;
    if let Some(include) = matrix.get("include") {
        let items = include.as_sequence().ok_or("`strategy.matrix.include` is not a static sequence")?;
        for item in items {
            let _ = matrix_entry_pairs(item, "include", &mut budget)?;
        }
        // A valid include either attaches to an existing row or creates one.
        if !items.is_empty() {
            return Ok(true);
        }
    }
    if !base.definite.rows.is_empty() {
        return Ok(true);
    }
    if let Some(reason) = base.definite.reason {
        return Err(reason);
    }
    if base.had_product {
        Ok(false)
    } else {
        Err("`strategy.matrix` produces no combinations".into())
    }
}

fn checked_matrix(job: &Mapping) -> Result<&Mapping, String> {
    let missing = "`strategy.matrix` is missing or not a static mapping";
    let strategy = job.get("strategy").and_then(Value::as_mapping).ok_or(missing)?;
    if strategy.contains_key("<<") {
        return Err("`strategy` uses a YAML merge key".into());
    }
    let matrix = strategy.get("matrix").and_then(Value::as_mapping).ok_or(missing)?;
    if matrix.contains_key("<<") {
        return Err("`strategy.matrix` uses a YAML merge key".into());
    }
    Ok(matrix)
}

pub(super) fn unoverwritten_base_rows<'a>(
    job: &'a Mapping,
    referenced_paths: &[&[&str]],
) -> Option<Vec<Row<'a>>> {
    let strategy = job.get("strategy").and_then(Value::as_mapping)?;
    let matrix = (!strategy.contains_key("<<"))
        .then(|| strategy.get("matrix").and_then(Value::as_mapping))??;
    if matrix.contains_key("<<") || matrix.contains_key("exclude") {
        return None;
    }
    if let Some(include) = matrix.get("include") {
        let touches = include.as_sequence()?.iter().any(|item| {
            item.as_mapping().is_none_or(|map| {
                map.contains_key("<<")
                    || map.keys().any(|k| {
                        k.as_str()
                            .is_none_or(|n| referenced_paths.iter().any(|path| path[0].eq_ignore_ascii_case(n)))
                    })
            })
        });
        if touches {
            return None;
        }
    }
    base_matrix_rows(matrix, &mut RowBudget(MAX_ROW_BYTES), &mut ComparisonBudget::default()).ok().map(|base| base.definite.rows).filter(|rows| !rows.is_empty())
}

fn matrix_entry_pairs<'a>(item: &'a Value, kind: &str, budget: &mut RowBudget) -> Result<Pairs<'a>, String> {
    let entry = item
        .as_mapping()
        .ok_or_else(|| format!("`strategy.matrix.{kind}` contains a non-mapping entry"))?;
    if entry.contains_key("<<") {
        return Err(format!("`strategy.matrix.{kind}` uses a YAML merge key"));
    }
    budget.entries(entry.len())?;
    entry
        .iter()
        .map(|(k, v)| {
            let key = k.as_str().ok_or_else(|| format!("`strategy.matrix.{kind}` has a non-string key"))?;
            Ok((budget.key(key)?, v))
        })
        .collect()
}
