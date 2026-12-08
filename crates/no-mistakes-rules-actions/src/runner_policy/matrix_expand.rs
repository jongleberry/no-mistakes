use serde_yaml::{Mapping, Value};
use std::{collections::BTreeMap, sync::Arc};

use self::comparison::ComparisonBudget;
use self::enumeration::base_matrix_rows;
use self::includes::{apply_includes, retain_after_base_limit};

mod comparison;
mod enumeration;
mod includes;

#[cfg(test)]
mod tests;

const MAX_MATRIX_ROWS: usize = 512;
const MAX_ROW_BYTES: usize = 16 * 1024 * 1024;
const ROW_ENTRY_BYTES: usize = 64;

pub(super) type Row<'a> = BTreeMap<Arc<str>, &'a Value>;
type Pairs<'a> = Vec<(Arc<str>, &'a Value)>;

#[derive(Debug, Default)]
pub(in crate::runner_policy) struct Expansion<'a> {
    pub(super) rows: Vec<Row<'a>>,
    pub(super) reason: Option<String>,
}

struct RowBudget(usize);

impl RowBudget {
    fn reserve(&mut self, bytes: usize) -> Result<(), String> {
        self.0 = self
            .0
            .checked_sub(bytes)
            .ok_or("`strategy.matrix` exceeds its row byte budget")?;
        Ok(())
    }

    fn key(&mut self, name: &str, entry: Option<&str>) -> Result<Arc<str>, String> {
        self.reserve(name.len().saturating_mul(2))?;
        if name.contains("${{") {
            return Err(match entry {
                Some(kind) => format!("`strategy.matrix.{kind}` uses a dynamic key"),
                None => "`strategy.matrix` uses a dynamic axis name".to_owned(),
            });
        }
        Ok(Arc::from(name.to_ascii_lowercase()))
    }

    pub(super) fn entries(&mut self, count: usize) -> Result<(), String> {
        self.reserve(count.saturating_mul(ROW_ENTRY_BYTES))
    }
}

pub(in crate::runner_policy) fn expand_matrix_for_paths<'a>(
    job: &'a Mapping,
    referenced_paths: &[&[&str]],
) -> Result<Expansion<'a>, String> {
    let matrix = checked_matrix(job)?;
    let mut budget = RowBudget(MAX_ROW_BYTES);
    let mut comparisons = ComparisonBudget::default();
    let base = base_matrix_rows(matrix, &mut budget, &mut comparisons)?;
    let mut expanded = base.definite;
    let include = matrix.get("include");
    if base.limit_exhausted {
        retain_after_base_limit(
            &mut expanded,
            include,
            referenced_paths,
            &mut budget,
            &mut comparisons,
        );
        return Ok(expanded);
    }
    if let Err(reason) = apply_includes(
        &mut expanded,
        &base.possible,
        include,
        referenced_paths,
        &mut budget,
        &mut comparisons,
    ) {
        expanded.reason = Some(match expanded.reason {
            Some(previous) => format!("{previous}; {reason}"),
            None => reason,
        });
    }
    (base.had_product || expanded.reason.is_some() || !expanded.rows.is_empty())
        .then_some(expanded)
        .ok_or_else(|| "`strategy.matrix` produces no combinations".into())
}

pub(super) enum LiteralSurvival {
    Exists,
    Empty,
    ExistsWithUncertainty(String),
}

pub(super) fn literal_matrix_survives(job: &Mapping) -> Result<LiteralSurvival, String> {
    let Some(strategy) = job.get("strategy") else {
        return Ok(LiteralSurvival::Exists);
    };
    let strategy = strategy.as_mapping().ok_or("`strategy` is not a mapping")?;
    if !strategy.contains_key("matrix") && !strategy.contains_key("<<") {
        return Ok(LiteralSurvival::Exists);
    }
    let matrix = checked_matrix(job)?;
    let mut budget = RowBudget(MAX_ROW_BYTES);
    let base = base_matrix_rows(matrix, &mut budget, &mut ComparisonBudget::default())?;
    let survives = !base.definite.rows.is_empty();
    let includes_create_row = match literal_has_include(matrix.get("include"), &mut budget) {
        Ok(has_include) => has_include,
        Err(reason) if survives => return Ok(LiteralSurvival::ExistsWithUncertainty(reason)),
        Err(reason) => return Err(reason),
    };
    if survives || includes_create_row {
        if base.limit_exhausted {
            if let Some(reason) = base.definite.reason {
                return Ok(LiteralSurvival::ExistsWithUncertainty(reason));
            }
        }
        return Ok(LiteralSurvival::Exists);
    }
    if let Some(reason) = base.definite.reason {
        return Err(reason);
    }
    if base.had_product {
        Ok(LiteralSurvival::Empty)
    } else {
        Err("`strategy.matrix` produces no combinations".into())
    }
}

fn literal_has_include(include: Option<&Value>, budget: &mut RowBudget) -> Result<bool, String> {
    let Some(include) = include else {
        return Ok(false);
    };
    let items = include
        .as_sequence()
        .ok_or("`strategy.matrix.include` is not a static sequence")?;
    for item in items {
        let _ = matrix_entry_pairs(item, "include", budget)?;
    }
    // A valid include either attaches to an existing row or creates one.
    Ok(!items.is_empty())
}

fn checked_matrix(job: &Mapping) -> Result<&Mapping, String> {
    let missing = "`strategy.matrix` is missing or not a static mapping";
    let strategy = job
        .get("strategy")
        .and_then(Value::as_mapping)
        .ok_or(missing)?;
    if strategy.contains_key("<<") {
        return Err("`strategy` uses a YAML merge key".into());
    }
    let matrix = strategy
        .get("matrix")
        .and_then(Value::as_mapping)
        .ok_or(missing)?;
    if matrix.contains_key("<<") {
        return Err("`strategy.matrix` uses a YAML merge key".into());
    }
    Ok(matrix)
}

fn matrix_entry_pairs<'a>(
    item: &'a Value,
    kind: &str,
    budget: &mut RowBudget,
) -> Result<Pairs<'a>, String> {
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
            let key = crate::runner_policy::workflow_yaml::key_as_str(k)
                .ok_or_else(|| format!("`strategy.matrix.{kind}` has a non-string key"))?;
            Ok((budget.key(key, Some(kind))?, v))
        })
        .collect()
}
