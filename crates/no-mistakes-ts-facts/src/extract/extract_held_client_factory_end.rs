use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, ComputedMemberExpression, Expression};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::extract) enum ReleaseKind<'a> {
    SyncDispose,
    AsyncDispose,
    AwaitedMethod(&'a str),
}

pub(super) fn awaited_call_span(init: &Expression<'_>) -> Option<(u32, u32)> {
    let Expression::AwaitExpression(wait) = unwrap_ts_wrappers(init) else {
        return None;
    };
    let Expression::CallExpression(call) = unwrap_ts_wrappers(&wait.argument) else {
        return None;
    };
    (!call.optional).then_some((call.span.start, call.span.end))
}

fn has_end_method(groups: &[Arc<[String]>], method: &str) -> bool {
    method != "release" && groups.iter().any(|g| g.iter().any(|n| n == method))
}

fn computed_end_kind<'a>(
    member: &'a ComputedMemberExpression<'a>,
    awaited: bool,
    groups: &[Arc<[String]>],
) -> Option<(&'a str, ReleaseKind<'a>)> {
    let Expression::Identifier(id) = unwrap_ts_wrappers(&member.object) else {
        return None;
    };
    let receiver = id.name.as_str();
    match unwrap_ts_wrappers(&member.expression) {
        Expression::StaticMemberExpression(sym)
            if !sym.optional
                && matches!(unwrap_ts_wrappers(&sym.object), Expression::Identifier(s) if s.name == "Symbol") =>
        {
            match sym.property.name.as_str() {
                "dispose" => Some((receiver, ReleaseKind::SyncDispose)),
                "asyncDispose" if awaited => Some((receiver, ReleaseKind::AsyncDispose)),
                _ => None,
            }
        }
        Expression::StringLiteral(lit) if awaited => {
            let method = lit.value.as_str()?;
            has_end_method(groups, method).then_some((receiver, ReleaseKind::AwaitedMethod(method)))
        }
        _ => None,
    }
}

fn promise_chain_receiver<'a>(callee: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    match unwrap_ts_wrappers(callee) {
        Expression::StaticMemberExpression(member)
            if !member.optional
                && matches!(member.property.name.as_str(), "then" | "catch" | "finally") =>
        {
            Some(unwrap_ts_wrappers(&member.object))
        }
        Expression::ComputedMemberExpression(member) if !member.optional => {
            let Expression::StringLiteral(lit) = unwrap_ts_wrappers(&member.expression) else {
                return None;
            };
            matches!(lit.value.as_str(), Some("then" | "catch" | "finally"))
                .then(|| unwrap_ts_wrappers(&member.object))
        }
        _ => None,
    }
}

fn direct_end_call<'a>(
    call: &'a CallExpression<'a>,
    awaited: bool,
    groups: &[Arc<[String]>],
) -> Option<(&'a str, ReleaseKind<'a>)> {
    if call.optional {
        return None;
    }
    match unwrap_ts_wrappers(&call.callee) {
        Expression::StaticMemberExpression(member) if awaited && !member.optional => {
            let Expression::Identifier(id) = unwrap_ts_wrappers(&member.object) else {
                return None;
            };
            let method = member.property.name.as_str();
            has_end_method(groups, method)
                .then_some((id.name.as_str(), ReleaseKind::AwaitedMethod(method)))
        }
        Expression::ComputedMemberExpression(member) if !member.optional => {
            computed_end_kind(member, awaited, groups)
        }
        _ => None,
    }
}

pub(super) fn factory_end_expr<'a>(
    expr: &'a Expression<'a>,
    groups: &[Arc<[String]>],
) -> Option<(&'a str, ReleaseKind<'a>, &'a CallExpression<'a>)> {
    if groups.is_empty() {
        return None;
    }
    let (awaited, inner) = match unwrap_ts_wrappers(expr) {
        Expression::AwaitExpression(wait) => (true, unwrap_ts_wrappers(&wait.argument)),
        other => (false, other),
    };
    let Expression::CallExpression(outer_call) = inner else {
        return None;
    };
    let mut current = outer_call.as_ref();
    loop {
        if let Some((name, kind)) = direct_end_call(current, awaited, groups) {
            return Some((name, kind, outer_call));
        }
        if !awaited || current.optional {
            return None;
        }
        let Expression::CallExpression(next_call) = promise_chain_receiver(&current.callee)? else {
            return None;
        };
        current = next_call.as_ref();
    }
}
