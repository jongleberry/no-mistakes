use super::super::super::value::Values;
use super::super::super::{Environment, Scope, Value};
use crate::fx::{FxHashMap, FxHashSet};
use std::sync::Arc;

pub(super) fn remap_scope(scope: &Scope, remap: &[Environment]) -> Scope {
    remap_scope_with(scope, &|env| remap.get(env).copied().unwrap_or(env))
}

pub(in crate::codebase::postgres::query_annotation) fn remap_captured_scope(
    scope: &Scope,
    old_env: Environment,
    new_env: Environment,
    prefix: usize,
) -> Option<Scope> {
    let mut seen = FxHashSet::default();
    if !scope
        .values()
        .all(|value| envs_satisfy(value, &|env| env == old_env || env < prefix, &mut seen))
    {
        return None;
    }
    Some(remap_scope_with(scope, &|env| {
        if env == old_env {
            new_env
        } else {
            env
        }
    }))
}

pub(super) fn remap_scope_strict(
    scope: &Scope,
    remap: &FxHashMap<Environment, Environment>,
) -> Option<Scope> {
    let mut seen = FxHashSet::default();
    if !scope
        .values()
        .all(|value| envs_satisfy(value, &|env| remap.contains_key(&env), &mut seen))
    {
        return None;
    }
    Some(remap_scope_with(scope, &|env| remap[&env]))
}

fn remap_scope_with(scope: &Scope, remap: &impl Fn(Environment) -> Environment) -> Scope {
    let mut needs_memo = FxHashMap::default();
    if !scope
        .values()
        .any(|value| needs_remap(value, remap, &mut needs_memo))
    {
        return scope.clone();
    }
    let mut rebuilt = FxHashMap::default();
    let values = scope
        .iter()
        .map(|(name, value)| {
            (
                name.clone(),
                remap_value(value, remap, &mut needs_memo, &mut rebuilt),
            )
        })
        .collect::<FxHashMap<_, _>>();
    Scope::from(values)
}

fn envs_satisfy(
    value: &Value,
    pred: &impl Fn(Environment) -> bool,
    seen: &mut FxHashSet<*const ()>,
) -> bool {
    match value {
        Value::Function(_, _, env) => pred(*env),
        Value::Promise(inner) | Value::Evaluated(inner, _) => envs_satisfy(inner, pred, seen),
        Value::Aggregate(items)
        | Value::References(items)
        | Value::Object(items)
        | Value::Record(items, _)
        | Value::Joined(items)
        | Value::Possible(items) => {
            if !seen.insert(items.identity()) {
                return true;
            }
            items.iter().all(|item| envs_satisfy(item, pred, seen))
        }
        _ => true,
    }
}

fn needs_remap(
    value: &Value,
    remap: &impl Fn(Environment) -> Environment,
    memo: &mut FxHashMap<*const (), bool>,
) -> bool {
    match value {
        Value::Function(_, _, env) => remap(*env) != *env,
        Value::Promise(inner) | Value::Evaluated(inner, _) => needs_remap(inner, remap, memo),
        Value::Aggregate(items)
        | Value::References(items)
        | Value::Object(items)
        | Value::Record(items, _)
        | Value::Joined(items)
        | Value::Possible(items) => {
            let id = items.identity();
            if let Some(&cached) = memo.get(&id) {
                return cached;
            }
            let result = items.iter().any(|item| needs_remap(item, remap, memo));
            memo.insert(id, result);
            result
        }
        _ => false,
    }
}

fn remap_values(
    items: &Values,
    remap: &impl Fn(Environment) -> Environment,
    needs_memo: &mut FxHashMap<*const (), bool>,
    rebuilt: &mut FxHashMap<*const (), Values>,
) -> Values {
    let id = items.identity();
    if let Some(cached) = rebuilt.get(&id) {
        return cached.clone();
    }
    let next = Values::from(
        items
            .iter()
            .map(|item| remap_value(item, remap, needs_memo, rebuilt))
            .collect::<Vec<_>>(),
    );
    rebuilt.insert(id, next.clone());
    next
}

fn remap_value(
    value: &Value,
    remap: &impl Fn(Environment) -> Environment,
    needs_memo: &mut FxHashMap<*const (), bool>,
    rebuilt: &mut FxHashMap<*const (), Values>,
) -> Value {
    if !needs_remap(value, remap, needs_memo) {
        return value.clone();
    }
    match value {
        Value::Function(function, path, env) => {
            Value::Function(Arc::clone(function), Arc::clone(path), remap(*env))
        }
        Value::Promise(inner) => {
            Value::Promise(Box::new(remap_value(inner, remap, needs_memo, rebuilt)))
        }
        Value::Evaluated(inner, exact) => Value::Evaluated(
            Box::new(remap_value(inner, remap, needs_memo, rebuilt)),
            *exact,
        ),
        Value::Aggregate(items) => {
            Value::Aggregate(remap_values(items, remap, needs_memo, rebuilt))
        }
        Value::References(items) => {
            Value::References(remap_values(items, remap, needs_memo, rebuilt))
        }
        Value::Object(items) => Value::Object(remap_values(items, remap, needs_memo, rebuilt)),
        Value::Record(items, keys) => Value::Record(
            remap_values(items, remap, needs_memo, rebuilt),
            keys.clone(),
        ),
        Value::Joined(items) => Value::Joined(remap_values(items, remap, needs_memo, rebuilt)),
        Value::Possible(items) => Value::Possible(remap_values(items, remap, needs_memo, rebuilt)),
        _ => value.clone(),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "remap_tests.rs"]
mod tests;
