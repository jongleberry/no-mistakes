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
