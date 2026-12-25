//! Helpers for options objects built with empty-object fallbacks or spreads.

use super::body::{BodyWalker, TrackedBinding};
use super::body_alias::resolve_tracked_expr;
use super::body_proof::Held;
use super::body_spread::{Fields, Spreads};
use super::library_built::built;
use super::model::ExecutorOrigin;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Expression, LogicalOperator, ObjectExpression, ObjectPropertyKind, SpreadElement,
};

/// Unwraps `expr ?? {}` and `expr || {}` (recursively) to `expr`.
pub(in crate::embedded::walk) fn unwrap_empty_object_fallback<'a>(
    mut expr: &'a Expression<'a>,
) -> &'a Expression<'a> {
    loop {
        let unwrapped = unwrap_ts_wrappers(expr);
        match unwrapped {
            Expression::LogicalExpression(logical)
                if matches!(
                    logical.operator,
                    LogicalOperator::Coalesce | LogicalOperator::Or
                ) && matches!(
                    unwrap_ts_wrappers(&logical.right),
                    Expression::ObjectExpression(empty) if empty.properties.is_empty()
                ) =>
            {
                expr = &logical.left;
            }
            _ => return unwrapped,
        }
    }
}

pub(super) fn with_excluded(mut origin: ExecutorOrigin, excluded: &[String]) -> ExecutorOrigin {
    if excluded.is_empty() {
        return origin;
    }
    match &mut origin {
        ExecutorOrigin::Param(i) => ExecutorOrigin::Rest(*i, excluded.to_vec()),
        ExecutorOrigin::Rest(_, existing) => {
            for key in excluded {
                if !existing.contains(key) {
                    existing.push(key.clone());
                }
            }
            origin
        }
        _ => origin,
    }
}

/// Whether `object` spreads a local `const` or module object whose fields are known.
pub(super) fn has_known_spread<'a>(
    walker: &BodyWalker<'a, '_>,
    object: &ObjectExpression<'a>,
) -> bool {
    object.properties.iter().any(|property| {
        matches!(
            property,
            ObjectPropertyKind::SpreadProperty(spread)
                if walker.spread_fields(&spread.argument).is_some()
                    || walker.module_object(&spread.argument).is_some()
        )
    })
}

pub(super) fn spread_object_entry<'a>(
    walker: &BodyWalker<'a, '_>,
    spread: &SpreadElement<'a>,
    fields: &Fields,
    spreads: &mut Spreads,
    unknown_spread: &mut bool,
) -> Option<Fields> {
    if let Some(known) = walker.spread_fields(&spread.argument) {
        if let Some(inner) = built(walker, &spread.argument) {
            if inner.unknown_spread {
                *unknown_spread = true;
            }
            spreads.extend(
                inner
                    .spreads
                    .iter()
                    .map(|(b, ex)| (b.clone().passed_by(&spread.argument), ex.clone())),
            );
        }
        return Some(known);
    }
    if let Some(names) = walker.module_object(&spread.argument) {
        return Some(names.iter().map(|n| (n.clone(), Held::Unread)).collect());
    }
    if let Some(tracked) = resolve_tracked_expr(walker, &spread.argument) {
        if fields.iter().any(|(_, h)| h.any_executor().is_some()) {
            return None;
        }
        spreads.push((tracked, Vec::new()));
        return Some(Vec::new());
    }
    let no_executors = fields.iter().all(|(_, h)| h.any_executor().is_none()) && spreads.is_empty();
    let plain_fallback = matches!(
        unwrap_empty_object_fallback(&spread.argument),
        Expression::Identifier(id)
            if !walker.is_arguments_read(&spread.argument) && id.name != "arguments"
    );
    if no_executors && plain_fallback {
        *unknown_spread = true;
        Some(Vec::new())
    } else {
        None
    }
}

pub(super) fn exclude_key(spreads: &mut [(TrackedBinding, Vec<String>)], key: &str) {
    for (_, excluded) in spreads {
        if !excluded.iter().any(|existing| existing == key) {
            excluded.push(key.to_owned());
        }
    }
}
