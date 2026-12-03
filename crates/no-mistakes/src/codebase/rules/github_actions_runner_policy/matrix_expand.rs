use serde_yaml::{Mapping, Value};
use std::{collections::BTreeMap, sync::Arc};

use self::enumeration::base_matrix_rows;

mod enumeration;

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

pub(super) fn expand_matrix(job: &Mapping) -> Result<Expansion<'_>, String> {
    let missing = "`strategy.matrix` is missing or not a static mapping";
    let strategy = job.get("strategy").and_then(Value::as_mapping).ok_or(missing)?;
    if strategy.contains_key("<<") {
        return Err("`strategy` uses a YAML merge key".into());
    }
    let matrix = strategy.get("matrix").and_then(Value::as_mapping).ok_or(missing)?;
    if matrix.contains_key("<<") {
        return Err("`strategy.matrix` uses a YAML merge key".into());
    }
    let mut budget = RowBudget(MAX_ROW_BYTES);
    let mut expanded = base_matrix_rows(matrix, &mut budget)?;
    apply_includes(&mut expanded, matrix.get("include"), &mut budget)?;
    (expanded.reason.is_some() || !expanded.rows.is_empty())
        .then_some(expanded)
        .ok_or_else(|| "`strategy.matrix` produces no combinations".into())
}

pub(super) fn unoverwritten_base_rows<'a>(
    job: &'a Mapping,
    referenced_roots: &[&str],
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
                            .is_none_or(|n| referenced_roots.iter().any(|r| r.eq_ignore_ascii_case(n)))
                    })
            })
        });
        if touches {
            return None;
        }
    }
    base_matrix_rows(matrix, &mut RowBudget(MAX_ROW_BYTES)).ok().map(|expanded| expanded.rows).filter(|rows| !rows.is_empty())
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

fn entry_matches_row(
    row: &Row<'_>,
    pairs: &[(Arc<str>, &Value)],
    allow_missing: bool,
) -> Result<bool, String> {
    let mut uncertain = None;
    for (k, v) in pairs {
        match row.get(k.as_ref()).copied() {
            None if allow_missing => {}
            None => return Ok(false),
            Some(existing) => match comparison_uncertainty(existing).or_else(|| comparison_uncertainty(v)) {
                Some(reason) => { uncertain.get_or_insert(reason); }
                None if !values_equal(existing, v) => return Ok(false),
                None => {}
            },
        }
    }
    if let Some(reason) = uncertain {
        let kind = if allow_missing { "include" } else { "exclude" };
        return Err(format!("`strategy.matrix.{kind}` compares {reason}"));
    }
    Ok(true)
}

fn values_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64().zip(y.as_f64()).is_some_and(|(fx, fy)| fx == fy),
        (Value::Sequence(x), Value::Sequence(y)) => x.len() == y.len() && x.iter().zip(y).all(|(l, r)| values_equal(l, r)),
        (Value::Mapping(x), Value::Mapping(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|yv| values_equal(v, yv)))
        }
        _ => a == b,
    }
}

fn comparison_uncertainty(value: &Value) -> Option<&'static str> {
    match value {
        Value::String(text) => text.contains("${{").then_some("a dynamic matrix value"),
        Value::Sequence(items) => items.iter().find_map(comparison_uncertainty),
        Value::Mapping(map) if map.contains_key("<<") => Some("a YAML merge key"),
        Value::Mapping(map) => map.values().find_map(comparison_uncertainty),
        Value::Tagged(tag) => comparison_uncertainty(&tag.value),
        _ => None,
    }
}

fn apply_includes<'a>(
    expanded: &mut Expansion<'a>,
    include: Option<&'a Value>,
    budget: &mut RowBudget,
) -> Result<(), String> {
    let Some(include) = include else {
        return Ok(());
    };
    let Some(items) = include.as_sequence() else {
        return Err("`strategy.matrix.include` is not a static sequence".into());
    };
    let rows = &mut expanded.rows;
    for row in rows.iter() {
        budget.entries(row.len())?;
    }
    let originals = rows.clone();
    let mut appended = Vec::new();
    for item in items {
        let pairs = matrix_entry_pairs(item, "include", budget)?;
        let mut matched = false;
        for (orig, row) in originals.iter().zip(rows.iter_mut()) {
            if entry_matches_row(orig, &pairs, true)? {
                matched = true;
                budget.entries(pairs.len())?;
                row.extend(pairs.iter().map(|(key, value)| (Arc::clone(key), *value)));
            }
        }
        // An include might match a discarded, uncertain original row.
        if !matched && expanded.reason.is_none() {
            if rows.len() + appended.len() >= MAX_MATRIX_ROWS {
                return Err("`strategy.matrix` exceeds static expansion limit".into());
            }
            budget.entries(pairs.len())?;
            appended.push(pairs.into_iter().collect());
        }
    }
    rows.extend(appended);
    Ok(())
}
