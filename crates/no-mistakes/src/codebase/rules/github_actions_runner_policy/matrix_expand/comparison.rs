use super::Row;
use crate::codebase::rules::github_actions_runner_policy::matrix::{LookupBudget, LookupError};
use serde_yaml::Value;
use std::{collections::BTreeMap, sync::Arc};

const MAX_COMPARISON_WORK: usize = 16 * 1024 * 1024;
mod nested;

const LIMIT: &str = "`strategy.matrix` exceeds static comparison work limit";

#[derive(Copy, Clone)]
struct ValueWork {
    size: usize,
    uncertain: Option<&'static str>,
}

#[derive(Debug)]
pub(super) enum Match {
    Yes,
    No,
    Uncertain(&'static str),
}

pub(super) struct ComparisonBudget {
    remaining: usize,
    visited: BTreeMap<usize, ValueWork>,
}

impl Default for ComparisonBudget {
    fn default() -> Self {
        Self { remaining: MAX_COMPARISON_WORK, visited: BTreeMap::new() }
    }
}

impl ComparisonBudget {
    pub(super) fn entry(
        &mut self,
        row: &Row<'_>,
        pairs: &[(Arc<str>, &Value)],
        allow_missing: bool,
    ) -> Result<Match, String> {
        self.charge(1)?;
        let mut uncertain = None;
        for (key, candidate) in pairs {
            self.charge(1 + key.len())?;
            match row.get(key.as_ref()).copied() {
                None if allow_missing => {}
                None => return Ok(Match::No),
                Some(existing) => {
                    let left = self.metadata(existing)?;
                    let right = self.metadata(candidate)?;
                    self.charge(left.size.saturating_add(right.size))?;
                    match self.compare_values(existing, candidate, !allow_missing) {
                        Match::Yes => {}
                        Match::No => return Ok(Match::No),
                        Match::Uncertain(reason) => { uncertain.get_or_insert(reason); }
                    }
                }
            }
        }
        Ok(uncertain.map_or(Match::Yes, Match::Uncertain))
    }

    pub(super) fn same_value(&mut self, left: Option<&&Value>, right: &Value) -> Result<bool, String> {
        let Some(left) = left.copied() else {
            return Ok(false);
        };
        if std::ptr::eq(left, right) {
            return Ok(true);
        }
        let left_meta = self.metadata(left)?;
        let right_meta = self.metadata(right)?;
        self.charge(left_meta.size.saturating_add(right_meta.size))?;
        Ok(values_equal(left, right))
    }

    fn metadata(&mut self, value: &Value) -> Result<ValueWork, String> {
        let key = std::ptr::from_ref(value).addr();
        if let Some(work) = self.visited.get(&key).copied() {
            return Ok(work);
        }
        self.charge(1)?;
        let mut work = ValueWork { size: 1, uncertain: None };
        match value {
            Value::String(text) => {
                self.charge(text.len())?;
                work.size += text.len();
                work.uncertain = text.contains("${{").then_some("a dynamic matrix value");
            }
            Value::Sequence(items) => {
                for item in items {
                    work.merge(self.metadata(item)?);
                }
            }
            Value::Mapping(map) => {
                if map.contains_key("<<") {
                    work.uncertain = Some("a YAML merge key");
                }
                for (key, item) in map {
                    work.merge(self.metadata(key)?);
                    work.merge(self.metadata(item)?);
                }
            }
            Value::Tagged(tag) => {
                work.merge(self.metadata(&tag.value)?);
            }
            _ => {}
        }
        self.visited.insert(key, work);
        Ok(work)
    }

    fn charge(&mut self, work: usize) -> Result<(), String> {
        self.remaining = self.remaining.checked_sub(work).ok_or(LIMIT)?;
        Ok(())
    }
}

impl ValueWork {
    fn merge(&mut self, child: Self) {
        self.size = self.size.saturating_add(child.size);
        self.uncertain = self.uncertain.or(child.uncertain);
    }
}

pub(super) fn static_axis_conflict(
    left: &Value,
    right: &Value,
    lookups: &mut LookupBudget,
) -> Result<bool, LookupError> {
    Ok(charge_static(left, lookups, 0)?
        && charge_static(right, lookups, 0)?
        && !values_equal(left, right))
}

fn charge_static(value: &Value, lookups: &mut LookupBudget, depth: usize) -> Result<bool, LookupError> {
    if depth >= 128 {
        return Ok(false);
    }
    lookups.examine(1)?;
    match value {
        Value::String(text) => {
            lookups.examine(text.len())?;
            Ok(!text.contains("${{"))
        }
        Value::Sequence(items) => {
            for item in items {
                if !charge_static(item, lookups, depth + 1)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        Value::Mapping(map) => {
            for (key, item) in map {
                if !matches!(key, Value::String(name) if name != "<<")
                    || !charge_static(key, lookups, depth + 1)?
                    || !charge_static(item, lookups, depth + 1)?
                {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        Value::Tagged(_) => Ok(false),
        _ => Ok(true),
    }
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

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
