use super::assigns;
use super::bindings::{self, Binding, Scope};
pub(super) use super::conditions::is_max_items_capped;
use super::syntax::int_literal;
use crate::facts::DynamoOpKind;
use ruff_python_ast::{CmpOp, ExceptHandler, Expr, ExprCall, Operator, Pattern, Stmt};
use std::collections::HashSet;

/// `(exits_loop, continues_loop)` control-flow summary for paginator loop bodies.
type Outcome = (bool, bool);

fn enumerate_inner<'a>(iter: &'a Expr, target: &Expr, scope: &Scope) -> (&'a Expr, Option<String>) {
    let Expr::Call(call) = iter else {
        return (iter, None);
    };
    let is_enum = matches!(call.func.as_ref(), Expr::Name(n) if n.id.as_str() == "enumerate" && !scope.contains_key("enumerate"));
    let Some(inner) = is_enum.then(|| call.arguments.args.first()).flatten() else {
        return (iter, None);
    };
    let elts = match target {
        Expr::Tuple(t) => t.elts.as_slice(),
        Expr::List(l) => l.elts.as_slice(),
        _ => &[],
    };
    let idx = match elts {
        [Expr::Name(n), _] => Some(n.id.to_string()),
        _ => None,
    };
    (inner, idx)
}

pub(super) fn paginate_loop_iter<'a>(
    iter: &'a Expr,
    target: &Expr,
    scope: &Scope,
) -> Option<(DynamoOpKind, &'a ExprCall, Option<String>)> {
    let (inner, idx) = enumerate_inner(iter, target, scope);
    let (kind, call) = paginate_call(inner, scope)?;
    Some((kind, call, idx))
}

pub(super) fn page_iter_loop(
    iter: &Expr,
    target: &Expr,
    scope: &Scope,
) -> Option<(usize, Option<String>)> {
    let (inner, idx) = enumerate_inner(iter, target, scope);
    let Expr::Name(name) = inner else { return None };
    match scope.get(name.id.as_str())? {
        Binding::PageIterator(op_idx) => Some((*op_idx, idx)),
        _ => None,
    }
}

pub(super) fn paginate_call<'a>(
    expr: &'a Expr,
    scope: &Scope,
) -> Option<(DynamoOpKind, &'a ExprCall)> {
    let Expr::Call(call) = expr else { return None };
    let Expr::Attribute(attr) = call.func.as_ref() else {
        return None;
    };
    if attr.attr.as_str() != "paginate" {
        return None;
    }
    match bindings::resolve_expr(&attr.value, scope)? {
        Binding::Paginator(kind) => Some((kind, call)),
        _ => None,
    }
}

pub(super) fn is_bounded_loop(body: &[Stmt], enum_index: Option<&str>, scope: &Scope) -> bool {
    eval_block(body).0 || has_counted_exit(body, enum_index, scope)
}

fn eval_block(stmts: &[Stmt]) -> Outcome {
    let mut cont = false;
    for stmt in stmts {
        let s = eval_stmt(stmt);
        cont |= s.1;
        if s.0 {
            return (!cont, cont);
        }
    }
    (false, cont)
}

fn eval_branches<'a>(bodies: impl IntoIterator<Item = &'a [Stmt]>, exhaustive: bool) -> Outcome {
    let (mut all_exit, mut cont) = (true, false);
    for body in bodies {
        let s = eval_block(body);
        all_exit &= s.0;
        cont |= s.1;
    }
    (exhaustive && all_exit && !cont, cont)
}

fn eval_stmt(stmt: &Stmt) -> Outcome {
    match stmt {
        Stmt::Break(_) | Stmt::Return(_) | Stmt::Raise(_) => (true, false),
        Stmt::Continue(_) => (false, true),
        Stmt::With(node) => eval_block(&node.body),
        Stmt::If(node) => {
            let has_else = node
                .elif_else_clauses
                .last()
                .is_some_and(|c| c.test.is_none());
            let bodies = std::iter::once(node.body.as_slice())
                .chain(node.elif_else_clauses.iter().map(|c| c.body.as_slice()));
            eval_branches(bodies, has_else)
        }
        Stmt::Match(node) => {
            let wild = node.cases.iter().any(|c| {
                c.guard.is_none()
                    && matches!(&c.pattern, Pattern::MatchAs(p) if p.pattern.is_none())
            });
            eval_branches(node.cases.iter().map(|c| c.body.as_slice()), wild)
        }
        Stmt::Try(node) => eval_try(node),
        _ => (false, false),
    }
}

fn eval_try(node: &ruff_python_ast::StmtTry) -> Outcome {
    let final_out = eval_block(&node.finalbody);
    if final_out.0 && !final_out.1 {
        return final_out;
    }
    let (body_out, else_out) = (eval_block(&node.body), eval_block(&node.orelse));
    let handlers = eval_branches(
        node.handlers
            .iter()
            .map(|ExceptHandler::ExceptHandler(h)| h.body.as_slice()),
        true,
    );
    let cont = final_out.1 || body_out.1 || else_out.1 || handlers.1;
    let normal = body_out.0 || (!body_out.1 && else_out.0);
    (normal && handlers.0 && !cont, cont)
}

fn has_counted_exit(body: &[Stmt], enum_index: Option<&str>, scope: &Scope) -> bool {
    let prefix: Vec<&Stmt> = body.iter().take_while(|s| !eval_stmt(s).1).collect();
    let counter = enum_index
        .filter(|idx| !modified_in(body, None, idx))
        .map(str::to_owned)
        .or_else(|| find_increment_counter(body, &prefix, scope));
    counter.is_some_and(|c| {
        prefix.iter().any(|s| {
            matches!(s, Stmt::If(n) if eval_block(&n.body).0 && cmp_bounds_counter(&n.test, &c))
        })
    })
}

fn find_increment_counter(body: &[Stmt], prefix: &[&Stmt], scope: &Scope) -> Option<String> {
    prefix.iter().enumerate().find_map(|(idx, stmt)| {
        let Stmt::AugAssign(aug) = stmt else {
            return None;
        };
        let Expr::Name(name) = aug.target.as_ref() else {
            return None;
        };
        let id = name.id.as_str();
        (aug.op == Operator::Add
            && int_literal(&aug.value).is_some_and(|n| n > 0)
            && matches!(scope.get(id), Some(Binding::IntVar(_)))
            && !modified_in(body, Some(idx), id))
        .then(|| id.to_owned())
    })
}

fn modified_in(body: &[Stmt], skip: Option<usize>, name: &str) -> bool {
    body.iter().enumerate().any(|(idx, stmt)| {
        if skip == Some(idx) {
            return false;
        }
        let mut set = HashSet::new();
        assigns::collect_assigned(std::slice::from_ref(stmt), &mut set);
        set.contains(name)
    })
}

fn cmp_bounds_counter(test: &Expr, counter: &str) -> bool {
    let Expr::Compare(cmp) = test else {
        return false;
    };
    let ([op], [lhs, rhs]) = (cmp.ops.as_ref(), cmp.operands.as_ref()) else {
        return false;
    };
    let is_name = |e: &Expr| matches!(e, Expr::Name(n) if n.id.as_str() == counter);
    match op {
        CmpOp::GtE | CmpOp::Gt => is_name(lhs) && int_literal(rhs).is_some(),
        CmpOp::LtE | CmpOp::Lt => int_literal(lhs).is_some() && is_name(rhs),
        _ => false,
    }
}
