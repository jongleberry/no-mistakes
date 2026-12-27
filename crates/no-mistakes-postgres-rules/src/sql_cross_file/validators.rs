use super::{unique_export, RegistryRoutes};
use crate::sql_cross_file::prepared::Facts;
use crate::sql_cross_file::prepared::FileFacts;
use crate::sql_cross_file::prepared::Graph;
use no_mistakes_ts_facts::extract::{CallableId, ValueExpression};
use std::path::Path;

mod metadata;
mod metadata_rows;
pub use metadata::helper_call as metadata_helper_call;
pub use metadata_rows::projection as metadata_row_projection;

pub fn is_finite_validator(
    graph: &dyn Graph,
    facts: &dyn Facts,
    routes: &RegistryRoutes<'_>,
    file: &Path,
    callee: &ValueExpression,
) -> bool {
    if metadata_helper_call(graph, facts, file, callee) {
        return true;
    }
    let ValueExpression::Named { name, .. } = callee else {
        return false;
    };
    callable_returns_literals(facts, file, name)
        || unique_export(graph, facts, routes, file, name).is_some_and(|unique| {
            unique.producer != *file
                && callable_returns_literals(facts, &unique.producer, &unique.exported)
        })
}

fn callable_returns_literals(facts: &dyn Facts, file: &Path, name: &str) -> bool {
    let Some(ts) = facts.get_ts_facts(file) else {
        return false;
    };
    if ts.parse_error.is_some() || ts.operational_error.is_some() {
        return false;
    }
    let ids: Vec<CallableId> = ts
        .callable_scope_ids
        .iter()
        .filter(|(_, scope)| scope == name || scope.ends_with(&format!(".{name}")))
        .map(|(id, _)| *id)
        .collect();
    if ids.iter().any(|id| returns_literals(ts, *id)) {
        return true;
    }
    ts.value_flow.bindings.iter().any(|binding| {
        binding.owner.is_none()
            && binding.name == name
            && matches!(&binding.value, ValueExpression::Callable(id) if returns_literals(ts, *id))
    })
}

fn returns_literals(ts: FileFacts<'_>, id: CallableId) -> bool {
    let mut any = false;
    ts.value_flow
        .returns
        .iter()
        .filter(|(owner, _)| *owner == id)
        .all(|(_, value)| {
            any = true;
            matches!(
                value,
                ValueExpression::Unknown | ValueExpression::Undefined | ValueExpression::Null
            )
        })
        && any
}

#[cfg(test)]
mod tests;

/// Only a direct read of the same unmodified parameter on every return
/// transfers that argument's provenance to the SQL identifier.
pub(super) fn forwarded_argument(
    graph: &dyn Graph,
    facts: &dyn Facts,
    routes: &RegistryRoutes<'_>,
    file: &Path,
    callee: &ValueExpression,
) -> Option<usize> {
    let ValueExpression::Named { name, scope, .. } = callee else {
        return None;
    };
    let ts = facts.get_ts_facts(file)?;
    if let Some(index) = forwarded(ts, scope.unwrap_or(0), name) {
        return Some(index);
    }
    if scope.unwrap_or(0) != 0 {
        return None;
    }
    let export = unique_export(graph, facts, routes, file, name)?;
    forwarded(facts.get_ts_facts(&export.producer)?, 0, &export.exported)
}

fn forwarded(ts: FileFacts<'_>, scope: usize, name: &str) -> Option<usize> {
    let mut ids = ts
        .callable_bindings
        .iter()
        .filter_map(|(s, n, id)| (*s == scope && n == name).then_some(*id))
        .chain(
            ts.value_flow
                .bindings
                .iter()
                .filter_map(|binding| match binding.value {
                    ValueExpression::Callable(id)
                        if binding.immutable && binding.scope == scope && binding.name == name =>
                    {
                        Some(id)
                    }
                    _ => None,
                }),
        );
    let id = ids.next()?;
    if ids.any(|other| other != id) {
        return None;
    }
    let mut result = None;
    for (_, value) in ts
        .value_flow
        .returns
        .iter()
        .filter(|(owner, _)| *owner == id)
    {
        let ValueExpression::Named {
            name,
            scope: Some(scope),
            ..
        } = value
        else {
            return None;
        };
        let parameter = ts.value_flow.parameters.iter().find(|param| {
            param.owner == id
                && param.name == *name
                && param.scope == *scope
                && param.projection.is_empty()
                && !param.has_default
                && param.invalidated_at.is_none()
                && param.mutation_contexts.is_empty()
        })?;
        if result
            .replace(parameter.index)
            .is_some_and(|old| old != parameter.index)
        {
            return None;
        }
    }
    result
}
