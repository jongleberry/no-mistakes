use crate::runner_policy::matrix_expand::Row;
use serde_yaml::Value;

pub const MAX_LOOKUP_WORK: usize = 4 * 1024 * 1024;

#[derive(Default)]
pub struct LookupBudget {
    remaining: usize,
}

impl LookupBudget {
    pub fn with_limit(remaining: usize) -> Self {
        Self { remaining }
    }

    pub fn examine(&mut self, cost: usize) -> Result<(), LookupError> {
        self.remaining = self
            .remaining
            .checked_sub(cost)
            .ok_or(LookupError::BudgetExceeded)?;
        Ok(())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum LookupError {
    Unresolved,
    BudgetExceeded,
}

pub(in crate::runner_policy::matrix) fn lookup_path<'a>(
    row: &Row<'a>,
    path: &[&str],
    budget: &mut LookupBudget,
) -> Result<Option<&'a Value>, LookupError> {
    let Some(first) = path.first() else {
        return Ok(None);
    };
    let mut current = None;
    for (key, value) in row {
        budget.examine(key.len().saturating_add(1))?;
        if key.eq_ignore_ascii_case(first) {
            current = Some(*value);
            break;
        }
    }
    let Some(current) = current else {
        return Ok(None);
    };
    lookup_nested(current, &path[1..], budget)
}

pub fn lookup_value_path<'a>(
    root: &'a Value,
    path: &[&str],
    budget: &mut LookupBudget,
) -> Result<Option<&'a Value>, LookupError> {
    budget.examine(1)?;
    lookup_nested(root, path, budget)
}

fn lookup_nested<'a>(
    mut current: &'a Value,
    path: &[&str],
    budget: &mut LookupBudget,
) -> Result<Option<&'a Value>, LookupError> {
    for key in path {
        if let Some(text) = current.as_str() {
            budget.examine(text.len().saturating_add(1))?;
            if text.contains("${{") {
                return Err(LookupError::Unresolved);
            }
        }
        let Some(map) = current.as_mapping() else {
            return Ok(None);
        };
        if map.contains_key("<<") {
            return Err(LookupError::Unresolved);
        }
        let mut found = None;
        for (candidate, value) in map {
            let name = super::scalar_string(candidate).ok_or(LookupError::Unresolved)?;
            budget.examine(name.len().saturating_add(1))?;
            if name.contains("${{") {
                return Err(LookupError::Unresolved);
            }
            if found.is_none() && name.eq_ignore_ascii_case(key) {
                found = Some(value);
            }
        }
        let Some(value) = found else { return Ok(None) };
        current = value;
    }
    Ok(Some(current))
}
