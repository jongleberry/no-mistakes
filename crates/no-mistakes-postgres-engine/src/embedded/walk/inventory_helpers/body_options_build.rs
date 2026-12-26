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
use oxc_span::GetSpan;

const MAX_SPREADS: usize = 16;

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
    fields: &mut Fields,
    spreads: &mut Spreads,
    unknown_spread: &mut bool,
) -> Option<Fields> {
    if let Some(known) = walker.spread_fields(&spread.argument) {
        if let Some(inner) = built(walker, &spread.argument) {
            let safe_for = |k: &str| {
                !inner.unknown_spread
                    && inner
                        .spreads
                        .iter()
                        .all(|(b, ex)| super::body_options_spread::spread_excludes(b, ex, k))
            };
            if fields
                .iter()
                .any(|(k, h)| h.any_executor().is_some() && !safe_for(k))
            {
                return None;
            }
            fields.retain(|(k, h)| h.any_executor().is_some() || safe_for(k));
            if inner.unknown_spread {
                *unknown_spread = true;
            }
            for (b, ex) in &inner.spreads {
                let passed = b.clone().passed_by(&spread.argument);
                if spreads
                    .iter()
                    .any(|(cur, cur_ex)| cur.origin == passed.origin && cur_ex == ex)
                {
                    continue;
                }
                if spreads.len() >= MAX_SPREADS {
                    return None;
                }
                spreads.push((passed, ex.clone()));
            }
        }
        return Some(known);
    }
    if let Some(names) = walker.module_object(&spread.argument) {
        return Some(names.iter().map(|n| (n.clone(), Held::Unread)).collect());
    }
    if let Some(tracked) = resolve_tracked_expr(walker, &spread.argument) {
        let overwrites = fields.iter().any(|(k, h)| {
            h.any_executor().is_some()
                && !super::body_options_spread::origin_excludes(&tracked.origin, k)
        });
        if overwrites || spreads.len() >= MAX_SPREADS {
            return None;
        }
        fields.retain(|(k, h)| {
            h.any_executor().is_some()
                || super::body_options_spread::origin_excludes(&tracked.origin, k)
        });
        spreads.push((tracked, Vec::new()));
        return Some(Vec::new());
    }
    let no_executors = fields.iter().all(|(_, h)| h.any_executor().is_none()) && spreads.is_empty();
    let arg = unwrap_empty_object_fallback(&spread.argument);
    let not_arguments = !walker.is_arguments_read(&spread.argument)
        && !matches!(arg, Expression::Identifier(id) if id.name == "arguments");
    if no_executors && not_arguments {
        fields.clear();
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

pub(super) fn record_built_member_read<'a>(
    walker: &mut BodyWalker<'a, '_>,
    expr: &Expression<'a>,
) -> bool {
    let Some(member) = expr.get_member_expr() else {
        return false;
    };
    let Some(prop) = member.static_property_name().and_then(|name| name.as_str()) else {
        return false;
    };
    let Some(built) = built(walker, member.object()).cloned() else {
        return false;
    };
    if walker.ctx.object_changes.directly_changed(built.declared) {
        return false;
    }
    let span = expr.span();
    if let Some((_, held)) = built.fields.iter().find(|(k, _)| k == prop) {
        if let Some(binding) = held.any_executor() {
            walker.mark_unresolved(binding.clone(), span);
            return true;
        }
        if matches!(held, Held::Another) {
            return true;
        }
    }
    for (spread, excluded) in &built.spreads {
        if !excluded.iter().any(|k| k == prop) {
            if let Some((origin, _)) = spread.origin.member(prop, spread.callable_only) {
                walker.mark_unresolved(
                    TrackedBinding {
                        origin,
                        callable_only: false,
                        gap: spread.gap,
                    },
                    span,
                );
            }
        }
    }
    true
}
