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
    summary(graph, facts, routes, file, callee) == ResultKind::Finite
}

pub(super) fn forwarded_argument(
    graph: &dyn Graph,
    facts: &dyn Facts,
    routes: &RegistryRoutes<'_>,
    file: &Path,
    callee: &ValueExpression,
) -> Option<usize> {
    match summary(graph, facts, routes, file, callee) {
        ResultKind::Argument(index) => Some(index),
        _ => None,
    }
}

fn summary(
    graph: &dyn Graph,
    facts: &dyn Facts,
    routes: &RegistryRoutes<'_>,
    file: &Path,
    callee: &ValueExpression,
) -> ResultKind {
    let ValueExpression::Named {
        name,
        scope,
        offset,
        ..
    } = callee
    else {
        return ResultKind::Opaque;
    };
    if let Some((producer, id)) = graph.unique_call(file, *offset) {
        let result = routes
            .returns(producer)
            .and_then(|index| index.results.get(id))
            .copied()
            .unwrap_or_default();
        // The graph unwraps bound functions. Only a direct binding or export
        // proves that written arguments still match the formal positions.
        if !matches!(result, ResultKind::Argument(_)) {
            return result;
        }
    }
    let scope = scope.unwrap_or(0);
    if let Some(kind) = routes
        .returns(file)
        .and_then(|index| index.lookup(scope, name))
    {
        return kind;
    }
    if scope != 0 {
        return ResultKind::Opaque;
    }
    unique_export(graph, facts, routes, file, name)
        .and_then(|unique| {
            routes
                .returns(&unique.producer)?
                .lookup(0, &unique.exported)
        })
        .unwrap_or_default()
}

use no_mistakes_ts_facts::fx::FxHashMap;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum ResultKind {
    #[default]
    Opaque,
    Finite,
    Argument(usize),
}

/// One summary per callable, including unproven and conflicting returns.
#[derive(Default)]
pub(super) struct Returns<'a> {
    names: FxHashMap<usize, FxHashMap<&'a str, Option<CallableId>>>,
    results: FxHashMap<CallableId, ResultKind>,
}

impl<'a> Returns<'a> {
    fn lookup(&self, scope: usize, name: &str) -> Option<ResultKind> {
        let id = self.names.get(&scope)?.get(name)?;
        Some(
            id.and_then(|id| self.results.get(&id).copied())
                .unwrap_or_default(),
        )
    }

    fn bind(&mut self, scope: usize, name: &'a str, id: CallableId) {
        self.names
            .entry(scope)
            .or_default()
            .entry(name)
            .and_modify(|old| {
                if *old != Some(id) {
                    *old = None;
                }
            })
            .or_insert(Some(id));
    }

    pub(super) fn collect(ts: FileFacts<'a>) -> Self {
        let mut index = Self::default();
        let flow = ts.value_flow;
        if ts.parse_error.is_some()
            || ts.operational_error.is_some()
            || flow.incomplete_reason.is_some()
        {
            return index;
        }
        for (scope, name, id) in ts.callable_bindings {
            index.bind(*scope, name, *id);
        }
        for (id, name) in ts.callable_scope_ids {
            index.bind(0, name, *id);
        }
        for binding in &flow.bindings {
            if let ValueExpression::Callable(id) = binding.value {
                if binding.immutable {
                    index.bind(binding.scope, &binding.name, id);
                }
            }
        }
        let mut parameters = FxHashMap::default();
        for param in &flow.parameters {
            if param.projection.is_empty()
                && !param.has_default
                && param.invalidated_at.is_none()
                && param.mutation_contexts.is_empty()
            {
                parameters.insert((param.owner, param.scope, param.name.as_str()), param.index);
            }
        }
        for (id, value) in &flow.returns {
            if flow.async_callables.contains(id)
                || flow.generator_callables.contains(id)
                || flow.opaque_identifier_returns.contains(id)
            {
                continue;
            }
            let kind = match value {
                ValueExpression::Unknown | ValueExpression::Undefined | ValueExpression::Null => {
                    ResultKind::Finite
                }
                ValueExpression::Named {
                    name,
                    scope: Some(scope),
                    ..
                } => parameters
                    .get(&(*id, *scope, name.as_str()))
                    .copied()
                    .map(ResultKind::Argument)
                    .unwrap_or_default(),
                _ => ResultKind::Opaque,
            };
            index
                .results
                .entry(*id)
                .and_modify(|old| {
                    if *old != kind {
                        *old = ResultKind::Opaque;
                    }
                })
                .or_insert(kind);
        }
        index
    }
}

#[cfg(test)]
mod tests;
