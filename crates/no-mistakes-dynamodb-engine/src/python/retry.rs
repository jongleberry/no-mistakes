use super::{
    bindings::{Binding, Scope},
    syntax::{int_literal, kwarg, str_literal},
};
use crate::{
    facts::DynamoOperationFact,
    native_retry::{field, Path},
};
use ruff_python_ast::{Expr, ExprCall, Number, Stmt, UnaryOp};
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

fn sleep(stmt: &Stmt, scope: &Scope, counter: Option<&Expr>) -> bool {
    let Stmt::Expr(e) = stmt else { return false };
    let Expr::Call(c) = e.value.as_ref() else {
        return false;
    };
    let Expr::Attribute(a) = c.func.as_ref() else {
        return false;
    };
    a.attr.as_str() == "sleep"
        && matches!(
            name(&a.value).and_then(|n| scope.get(n)),
            Some(Binding::TimeModule)
        )
        && c.arguments.keywords.is_empty()
        && matches!(&*c.arguments.args,[n] if exponential(n,counter,scope) || int_literal(n).is_some_and(|v|v>0)
        || matches!(n,Expr::NumberLiteral(l) if matches!(l.value,Number::Float(v) if v>0. && v.is_finite())))
}

pub(super) fn inside(
    body: &[Stmt],
    bounded: bool,
    scope: &Scope,
    counter: Option<&Expr>,
    exhaustion: impl FnOnce(&str, &str, &str) -> Path,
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
    let proof = |path| Some(Proof(call.start().to_u32(), path));
    let Some((target, rhs)) = body.get(1).and_then(assignment) else {
        return if bounded
            && (body.len() == 1 || (body.len() == 2 && sleep(&body[1], scope, counter)))
        {
            proof(Path::Full)
        } else {
            None
        };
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
        [] => false,
        [stmt] if sleep(stmt, scope, counter) => true,
        _ => return None,
    };
    proof(crate::native_retry::subset(bounded, delay, || {
        exhaustion(pending, response, key)
    }))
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

fn exponential(expr: &Expr, counter: Option<&Expr>, scope: &Scope) -> bool {
    use ruff_python_ast::Operator;
    let Some(id) = counter.and_then(name) else {
        return false;
    };
    let Expr::BinOp(b) = expr else { return false };
    match b.op {
        Operator::Pow => int_literal(&b.left) == Some(2) && name(&b.right) == Some(id),
        Operator::Add => {
            let Expr::Call(c) = b.right.as_ref() else {
                return false;
            };
            let Expr::Attribute(a) = c.func.as_ref() else {
                return false;
            };
            a.attr.as_str() == "random"
                && c.arguments.is_empty()
                && matches!(
                    name(&a.value).and_then(|v| scope.get(v)),
                    Some(Binding::RandomModule)
                )
                && exponential(&b.left, counter, scope)
        }
        _ => false,
    }
}
