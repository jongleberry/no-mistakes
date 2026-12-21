use super::assigns;
use super::bindings::{self, Binding, Scope};
use super::syntax::int_literal;
use crate::facts::DynamoOpKind;
use ruff_python_ast::{CmpOp, ExceptHandler, Expr, ExprCall, Operator, Pattern, Stmt};
use std::collections::HashSet;

#[derive(Clone, Copy, Default)]
struct Outcome {
    exit: bool,
    cont: bool,
}

impl Outcome {
    const fn new(exit: bool, cont: bool) -> Self {
        Self { exit, cont }
    }
}

pub(super) fn paginate_loop_iter<'a>(
    iter: &'a Expr,
    target: &Expr,
    scope: &Scope,
) -> Option<(DynamoOpKind, &'a ExprCall, Option<String>)> {
    if let Some((kind, call)) = paginate_call(iter, scope) {
        return Some((kind, call, None));
    }
    let Expr::Call(call) = iter else { return None };
    let Expr::Name(name) = call.func.as_ref() else {
        return None;
    };
    if name.id.as_str() != "enumerate" || scope.contains_key("enumerate") {
        return None;
    }
    let (kind, pcall) = paginate_call(call.arguments.args.first()?, scope)?;
    let elts = match target {
        Expr::Tuple(t) => t.elts.as_slice(),
        Expr::List(l) => l.elts.as_slice(),
        _ => &[],
    };
    let enum_index = match elts {
        [Expr::Name(n), _] => Some(n.id.to_string()),
        _ => None,
    };
    Some((kind, pcall, enum_index))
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
    eval_block(body).exit || has_counted_exit(body, enum_index, scope)
}

fn eval_block(stmts: &[Stmt]) -> Outcome {
    let mut cont = false;
    for stmt in stmts {
        let out = eval_stmt(stmt);
        cont |= out.cont;
        if out.exit {
            return Outcome::new(!cont, cont);
        }
    }
    Outcome::new(false, cont)
}

fn eval_branches<'a>(bodies: impl IntoIterator<Item = &'a [Stmt]>, exhaustive: bool) -> Outcome {
    let (mut all_exit, mut cont) = (true, false);
    for body in bodies {
        let out = eval_block(body);
        all_exit &= out.exit;
        cont |= out.cont;
    }
    Outcome::new(exhaustive && all_exit && !cont, cont)
}

fn eval_stmt(stmt: &Stmt) -> Outcome {
    match stmt {
        Stmt::Break(_) | Stmt::Return(_) | Stmt::Raise(_) => Outcome::new(true, false),
        Stmt::Continue(_) => Outcome::new(false, true),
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
        _ => Outcome::default(),
    }
}

fn eval_try(node: &ruff_python_ast::StmtTry) -> Outcome {
    let final_out = eval_block(&node.finalbody);
    if final_out.exit && !final_out.cont {
        return final_out;
    }
    let (body_out, else_out) = (eval_block(&node.body), eval_block(&node.orelse));
    let handlers = eval_branches(
        node.handlers
            .iter()
            .map(|ExceptHandler::ExceptHandler(h)| h.body.as_slice()),
        true,
    );
    let cont = final_out.cont || body_out.cont || else_out.cont || handlers.cont;
    let normal = body_out.exit || (!body_out.cont && else_out.exit);
    Outcome::new(normal && handlers.exit && !cont, cont)
}

fn has_counted_exit(body: &[Stmt], enum_index: Option<&str>, scope: &Scope) -> bool {
    let prefix: Vec<&Stmt> = body.iter().take_while(|s| !eval_stmt(s).cont).collect();
    let counter = enum_index
        .filter(|idx| !modified_in(body, None, idx))
        .map(str::to_owned)
        .or_else(|| find_increment_counter(body, &prefix, scope));
    counter.is_some_and(|c| {
        prefix.iter().any(|s| {
            matches!(s, Stmt::If(n) if eval_block(&n.body).exit && cmp_bounds_counter(&n.test, &c))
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
            && scope.get(id) == Some(&Binding::IntVar)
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
