//! Objects built once that hold an executor, as a library call is given them.

use super::body::{BodyWalker, ScopeBinding, TrackedBinding};
use super::body_alias::resolve_tracked_expr;
use super::model::ExecutorOrigin;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};

/// The `query` of an options object, whatever stands beside it: its own, or
/// that of an object built once that is spread into it. The later one wins,
/// also when it cannot be resolved.
pub(super) fn query_property<'a>(
    walker: &BodyWalker<'a, '_>,
    object: &ObjectExpression<'a>,
) -> Option<TrackedBinding> {
    object
        .properties
        .iter()
        .rev()
        .find_map(|property| match property {
            ObjectPropertyKind::ObjectProperty(p) => {
                let name = p.key.static_name().filter(|_| !p.key.is_computed())?;
                (name.as_str() == Some("query")).then(|| resolve_tracked_expr(walker, &p.value))
            }
            ObjectPropertyKind::SpreadProperty(spread) if is_built(walker, &spread.argument) => {
                named_query(walker, &spread.argument).map(Some)
            }
            _ => None,
        })
        .flatten()
}

/// A name bound to an object built once that holds an executor.
pub(super) fn is_built(walker: &BodyWalker<'_, '_>, value: &Expression<'_>) -> bool {
    matches!(
        unwrap_ts_wrappers(value),
        Expression::Identifier(id)
            if matches!(walker.lookup_binding(id.name.as_str()), Some(ScopeBinding::Options(_)))
    )
}

/// The `query` of options given by name: of an object built once, its own
/// `query`, or else that of the object spread into it.
pub(super) fn named_query<'a>(
    walker: &BodyWalker<'a, '_>,
    arg: &Expression<'a>,
) -> Option<TrackedBinding> {
    let held = match unwrap_ts_wrappers(arg) {
        Expression::Identifier(id) => walker.lookup_binding(id.name.as_str()),
        _ => None,
    };
    let Some(ScopeBinding::Options(fields)) = held else {
        return resolve_tracked_expr(walker, arg).map(query_of);
    };
    let field = |name: Option<&str>| fields.iter().find(|(key, _)| key.as_deref() == name);
    field(Some("query"))
        .map(|(_, binding)| binding.clone())
        .or_else(|| field(None).map(|(_, binding)| query_of(binding.clone())))
}

/// The `query` of an options parameter passed whole.
fn query_of(mut binding: TrackedBinding) -> TrackedBinding {
    if let ExecutorOrigin::Param(i) | ExecutorOrigin::Rest(i, _) = binding.origin {
        binding.origin = ExecutorOrigin::ParamProp(i, "query".into());
    }
    binding
}

/// The executors of every object built once that `value` is, or spreads.
pub(super) fn built_executors(
    walker: &BodyWalker<'_, '_>,
    value: &Expression<'_>,
) -> Vec<ExecutorOrigin> {
    match unwrap_ts_wrappers(value) {
        Expression::Identifier(id) => match walker.lookup_binding(id.name.as_str()) {
            Some(ScopeBinding::Options(fields)) => fields
                .iter()
                .map(|(_, binding)| binding.origin.clone())
                .collect(),
            _ => Vec::new(),
        },
        Expression::ObjectExpression(object) => object
            .properties
            .iter()
            .filter_map(|property| match property {
                ObjectPropertyKind::SpreadProperty(spread) => Some(&spread.argument),
                _ => None,
            })
            .flat_map(|spread| built_executors(walker, spread))
            .collect(),
        _ => Vec::new(),
    }
}
