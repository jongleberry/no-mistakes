use super::eval::BindingLookup;
use super::eval_values::MAX_DEPTH;
use crate::fx::FxHashSet;
use no_mistakes_ts_facts::ast::member_property_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    CallExpression, ChainElement, Expression, IdentifierReference, LogicalOperator, TSType,
    TSTypeName,
};
use oxc_semantic::Scoping;
use oxc_syntax::symbol::SymbolId;

pub(super) fn is_global_root_name(name: &str) -> bool {
    matches!(name, "globalThis" | "window" | "self" | "global")
}

pub(super) fn is_clone_call(call: &CallExpression<'_>) -> bool {
    unwrap_ts_wrappers(&call.callee)
        .as_member_expression()
        .and_then(member_property_name)
        .is_some_and(|name| name == "clone")
}

pub(super) fn is_request_ts_type_with(
    ty: &TSType<'_>,
    is_unbound: &mut dyn FnMut(&IdentifierReference<'_>) -> bool,
) -> bool {
    match ty {
        TSType::TSTypeReference(r) => match &r.type_name {
            TSTypeName::IdentifierReference(id) => {
                matches!(id.name.as_str(), "Request" | "RequestInfo") && is_unbound(id)
            }
            TSTypeName::QualifiedName(q) => {
                matches!(q.right.name.as_str(), "Request" | "RequestInfo")
                    && matches!(&q.left, TSTypeName::IdentifierReference(root)
                        if is_global_root_name(root.name.as_str()) && is_unbound(root))
            }
            _ => false,
        },
        TSType::TSUnionType(u) => u
            .types
            .iter()
            .any(|t| is_request_ts_type_with(t, is_unbound)),
        TSType::TSIntersectionType(i) => i
            .types
            .iter()
            .any(|t| is_request_ts_type_with(t, is_unbound)),
        TSType::TSParenthesizedType(p) => is_request_ts_type_with(&p.type_annotation, is_unbound),
        _ => false,
    }
}

pub(super) fn is_unbound_in(scoping: &Scoping, id: &IdentifierReference<'_>) -> bool {
    id.reference_id
        .get()
        .and_then(|r| scoping.get_reference(r).symbol_id())
        .is_none()
}

pub(super) fn is_global_callee_in(scoping: &Scoping, expr: &Expression<'_>, name: &str) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => id.name == name && is_unbound_in(scoping, id),
        other => other.as_member_expression().is_some_and(|m| {
            member_property_name(m).as_deref() == Some(name)
                && matches!(unwrap_ts_wrappers(m.object()), Expression::Identifier(root)
                    if is_global_root_name(root.name.as_str()) && is_unbound_in(scoping, root))
        }),
    }
}

pub(super) fn unwrap_input_tracking_request<'a>(
    mut expr: &'a Expression<'a>,
    lookup: &mut dyn BindingLookup,
) -> (&'a Expression<'a>, bool) {
    let mut wrapped_as_request = false;
    loop {
        match expr {
            Expression::ParenthesizedExpression(p) => expr = &p.expression,
            Expression::TSNonNullExpression(n) => expr = &n.expression,
            Expression::TSAsExpression(a) => {
                wrapped_as_request |=
                    is_request_ts_type_with(&a.type_annotation, &mut |id| !lookup.is_bound(id));
                expr = &a.expression;
            }
            Expression::TSSatisfiesExpression(a) => {
                wrapped_as_request |=
                    is_request_ts_type_with(&a.type_annotation, &mut |id| !lookup.is_bound(id));
                expr = &a.expression;
            }
            Expression::TSTypeAssertion(a) => {
                wrapped_as_request |=
                    is_request_ts_type_with(&a.type_annotation, &mut |id| !lookup.is_bound(id));
                expr = &a.expression;
            }
            _ => return (expr, wrapped_as_request),
        }
    }
}

pub(super) fn expr_is_visibly_request(expr: &Expression<'_>, scoping: &Scoping) -> bool {
    let is_req =
        |ty: &TSType<'_>| is_request_ts_type_with(ty, &mut |id| is_unbound_in(scoping, id));
    match expr {
        Expression::TSAsExpression(a) => {
            is_req(&a.type_annotation) || expr_is_visibly_request(&a.expression, scoping)
        }
        Expression::TSSatisfiesExpression(a) => {
            is_req(&a.type_annotation) || expr_is_visibly_request(&a.expression, scoping)
        }
        Expression::TSTypeAssertion(a) => {
            is_req(&a.type_annotation) || expr_is_visibly_request(&a.expression, scoping)
        }
        Expression::ParenthesizedExpression(p) => expr_is_visibly_request(&p.expression, scoping),
        Expression::TSNonNullExpression(n) => expr_is_visibly_request(&n.expression, scoping),
        Expression::NewExpression(n) => is_global_callee_in(scoping, &n.callee, "Request"),
        Expression::CallExpression(c) => is_clone_call(c),
        Expression::ChainExpression(ch) => {
            matches!(&ch.expression, ChainElement::CallExpression(c) if is_clone_call(c))
        }
        Expression::ConditionalExpression(c) => {
            expr_is_visibly_request(&c.consequent, scoping)
                || expr_is_visibly_request(&c.alternate, scoping)
        }
        Expression::LogicalExpression(l) => match l.operator {
            LogicalOperator::And => expr_is_visibly_request(&l.right, scoping),
            LogicalOperator::Or | LogicalOperator::Coalesce => {
                expr_is_visibly_request(&l.left, scoping)
                    || expr_is_visibly_request(&l.right, scoping)
            }
        },
        _ => false,
    }
}

pub(super) fn propagate_request_edges(
    edges: &[(SymbolId, SymbolId)],
    possible: &mut FxHashSet<SymbolId>,
) {
    for _ in 0..MAX_DEPTH {
        let mut changed = false;
        for &(target, source) in edges {
            if possible.contains(&source) && possible.insert(target) {
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

pub(super) fn push_request_expr_symbols(
    expr: &Expression<'_>,
    scoping: &Scoping,
    target: SymbolId,
    edges: &mut Vec<(SymbolId, SymbolId)>,
) {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => {
            if let Some(source) = id
                .reference_id
                .get()
                .and_then(|r| scoping.get_reference(r).symbol_id())
            {
                edges.push((target, source));
            }
        }
        Expression::ConditionalExpression(c) => {
            push_request_expr_symbols(&c.consequent, scoping, target, edges);
            push_request_expr_symbols(&c.alternate, scoping, target, edges);
        }
        Expression::LogicalExpression(l) => match l.operator {
            LogicalOperator::And => push_request_expr_symbols(&l.right, scoping, target, edges),
            LogicalOperator::Or | LogicalOperator::Coalesce => {
                push_request_expr_symbols(&l.left, scoping, target, edges);
                push_request_expr_symbols(&l.right, scoping, target, edges);
            }
        },
        _ => {}
    }
}
