use super::{
    bindings::{Binding, Scope},
    syntax::{int_literal, kwarg, str_literal},
};
use crate::{
    facts::DynamoOperationFact,
    native_retry::{field, Delay, Path},
};
use ruff_python_ast::{Expr, ExprCall, Stmt, UnaryOp};
use ruff_text_size::Ranged;

#[derive(Clone, Copy)]
pub(super) struct Proof(pub(super) u32, pub(super) Path);

pub(super) fn apply(proof: Option<Proof>, call: &ExprCall, op: &mut DynamoOperationFact) {
    if field(op.operation).is_none() {
        return;
    }
    proof
        .filter(|p| p.0 == call.start().to_u32())
        .map(|p| p.1)
        .unwrap_or(Path::Uncertain)
        .apply(op);
}

pub(super) fn name(expr: &Expr) -> Option<&str> {
    expr.as_name_expr().map(|n| n.id.as_str())
}

pub(super) fn assignment(stmt: &Stmt) -> Option<(&str, &Expr)> {
    let Stmt::Assign(a) = stmt else { return None };
    let [target] = a.targets.as_slice() else {
        return None;
    };
    Some((name(target)?, &a.value))
}

pub(super) fn subset(expr: &Expr, response: &str, key: &str) -> bool {
    match expr {
        Expr::Subscript(s) => {
            name(&s.value) == Some(response) && str_literal(&s.slice).as_deref() == Some(key)
        }
        Expr::Call(c) => {
            let Expr::Attribute(a) = c.func.as_ref() else {
                return false;
            };
            if name(&a.value) != Some(response)
                || a.attr.as_str() != "get"
                || !c.arguments.keywords.is_empty()
            {
                return false;
            }
            match &*c.arguments.args {
                [k] => str_literal(k).as_deref() == Some(key),
                [k, Expr::Dict(d)] => d.items.is_empty() && str_literal(k).as_deref() == Some(key),
                _ => false,
            }
        }
        _ => false,
    }
}

pub(super) fn key(call: &ExprCall) -> Option<&'static str> {
    match call.func.as_attribute_expr()?.attr.as_str() {
        "batch_get_item" => Some("UnprocessedKeys"),
        "batch_write_item" => Some("UnprocessedItems"),
        _ => None,
    }
}

pub(super) fn bounded(expr: &Expr, scope: &Scope) -> bool {
    let Expr::Call(call) = expr else {
        return false;
    };
    let [limit] = &*call.arguments.args else {
        return false;
    };
    let bound = int_literal(limit).or_else(|| match scope.get(name(limit)?)? {
        Binding::IntVar(n) => *n,
        _ => None,
    });
    matches!(scope.get("range"), Some(Binding::BuiltinRange))
        && name(&call.func) == Some("range")
        && call.arguments.keywords.is_empty()
        && bound.is_some_and(|n| n > 1)
}

fn sleep(stmt: &Stmt, scope: &Scope, counter: Option<&Expr>) -> Option<Delay> {
    let call = stmt.as_expr_stmt()?.value.as_call_expr()?;
    let a = call.func.as_attribute_expr()?;
    let [n] = &*call.arguments.args else {
        return None;
    };
    if a.attr.as_str() != "sleep"
        || !matches!(scope.get(name(&a.value)?), Some(Binding::TimeModule))
        || !call.arguments.keywords.is_empty()
    {
        return None;
    }
    if super::sign::sign(n, counter.and_then(name), scope) != Some(true) {
        return Some(Delay::Unknown);
    }
    Some(if n.is_number_literal_expr() {
        Delay::Literal
    } else {
        Delay::Computed
    })
}

pub(super) fn inside(
    body: &[Stmt],
    bounded: bool,
    scope: &Scope,
    counter: Option<&Expr>,
    exhaustion: Path,
) -> Option<Proof> {
    let (response, value) = assignment(body.first()?)?;
    let call = value.as_call_expr()?;
    let pending = name(kwarg(call, "RequestItems")?)?;
    let key = key(call)?;
    if counter.is_some_and(|c| name(c).is_none_or(|id| id == pending || id == response))
        || pending == response
        || [response, pending].iter().any(|id| {
            matches!(
                scope.get(*id),
                Some(Binding::TimeModule | Binding::RandomModule)
            )
        })
    {
        return None;
    }
    let start = call.start().to_u32();
    let Some((target, rhs)) = body.get(1).and_then(assignment) else {
        let full = match &body[1..] {
            [] => true,
            [s] => sleep(s, scope, counter)? != Delay::Unknown,
            _ => false,
        };
        return (full && bounded).then_some(Proof(start, Path::Full));
    };
    if target != pending || !subset(rhs, response, key) {
        return None;
    }
    let mut tail = &body[2..];
    if let [Stmt::If(i), rest @ ..] = tail {
        if matches!(i.test.as_ref(),Expr::UnaryOp(u) if u.op==UnaryOp::Not && name(&u.operand)==Some(pending))
            && super::response::exits(i)
        {
            tail = rest;
        }
    }
    let delay = match tail {
        [] => Delay::Immediate,
        [stmt] => sleep(stmt, scope, counter)?,
        _ => return None,
    };
    let path = crate::native_retry::subset(bounded, delay, exhaustion);
    Some(Proof(start, path))
}

pub(super) fn returned_call(expr: &Expr) -> Option<&ExprCall> {
    let (receiver, k) = match expr {
        Expr::Subscript(sub) => (sub.value.as_ref(), sub.slice.as_ref()),
        Expr::Call(c) => {
            let attr = c.func.as_attribute_expr()?;
            if attr.attr.as_str() != "get" {
                return Some(c);
            }
            (attr.value.as_ref(), c.arguments.args.first()?)
        }
        _ => return None,
    };
    let call = receiver.as_call_expr()?;
    (str_literal(k)?.as_str() == key(call)?).then_some(call)
}
