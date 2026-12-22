//! Joins bindings across branches and keeps deferred or looping writes conditional.

use super::scope::{self, Handle};
use super::Flow;
use std::collections::BTreeMap;
use syn::visit::Visit;
use syn::{BinOp, Expr, ExprBinary, ExprForLoop, ExprIf, ExprMatch, ExprWhile};

struct Checkpoint {
    scopes: Vec<BTreeMap<String, Handle>>,
    dead: bool,
    may_exit: bool,
}

pub(super) fn visit_if(flow: &mut Flow, expr: &ExprIf) {
    // The condition always runs. Keep the assignments it makes.
    flow.nested(|flow| flow.visit_expr(&expr.cond));
    if flow.dead {
        flow.may_exit = true;
        return;
    }
    let base = checkpoint(flow);
    flow.nested(|flow| flow.visit_block(&expr.then_branch));
    let then_branch = checkpoint(flow);
    restore(flow, &base);
    let else_branch = if let Some((_, else_expr)) = &expr.else_branch {
        flow.nested(|flow| flow.visit_expr(else_expr));
        checkpoint(flow)
    } else {
        base
    };
    restore(flow, &merged(&then_branch, &else_branch));
}

pub(super) fn visit_match(flow: &mut Flow, expr: &ExprMatch) {
    flow.nested(|flow| flow.visit_expr(&expr.expr));
    if flow.dead {
        flow.may_exit = true;
        return;
    }
    let mut base = checkpoint(flow);
    let mut acc: Option<Checkpoint> = None;
    for arm in &expr.arms {
        restore(flow, &base);
        let names = super::mutations::bindings(&arm.pat);
        flow.scopes.push(
            names
                .into_iter()
                .map(|name| (name, Handle::Unknown))
                .collect(),
        );
        if let syn::Pat::Guard(guard) = &arm.pat {
            // A failed guard leaves its effects for later arms. A pattern miss skips it.
            isolate(flow, |flow| flow.visit_expr(&guard.guard));
            base = checkpoint(flow);
            base.scopes.pop();
        }
        flow.nested(|flow| flow.visit_expr(&arm.body));
        flow.scopes.pop();
        let state = checkpoint(flow);
        acc = Some(match acc {
            None => state,
            Some(previous) => merged(&previous, &state),
        });
    }
    if let Some(state) = acc {
        restore(flow, &state);
    }
}

pub(super) fn visit_while(flow: &mut Flow, expr: &ExprWhile) {
    super::loops::stabilize(flow, |flow| {
        flow.visit_expr(&expr.cond);
        if !flow.dead {
            flow.visit_block(&expr.body);
        }
    });
    flow.nested(|flow| flow.visit_expr(&expr.cond));
    if flow.dead {
        flow.may_exit = true;
        return;
    }
    isolate(flow, |flow| flow.visit_block(&expr.body));
}

pub(super) fn visit_for(flow: &mut Flow, expr: &ExprForLoop) {
    flow.nested(|flow| flow.visit_expr(&expr.expr));
    if flow.dead {
        flow.may_exit = true;
        return;
    }
    let names = super::mutations::bindings(&expr.pat);
    flow.scopes.push(
        names
            .into_iter()
            .map(|name| (name, Handle::Unknown))
            .collect(),
    );
    super::loops::repeat(flow, |flow| flow.visit_block(&expr.body));
    flow.scopes.pop();
}

pub(super) fn isolate(flow: &mut Flow, visit: impl FnOnce(&mut Flow)) {
    let saved = checkpoint(flow);
    flow.nested(visit);
    let may_exit = flow.may_exit || (flow.dead && !saved.dead);
    let after = flow.scopes.clone();
    restore(flow, &saved);
    flow.may_exit = may_exit;
    // A changed alias affects subsequent executions only.
    flow.scopes = super::join::stacks(&saved.scopes, &after);
}

pub(super) fn deferred(flow: &mut Flow, visit: impl FnOnce(&mut Flow)) {
    let saved = checkpoint(flow);
    flow.nested(visit);
    restore(flow, &saved);
}

pub(super) fn compound_assign(flow: &mut Flow, expr: &ExprBinary) {
    if flow.probing || !is_compound(&expr.op) {
        return;
    }
    let Expr::Path(path) = &*expr.left else {
        return;
    };
    let Some(name) = path.path.get_ident() else {
        return;
    };
    let name = name.to_string();
    if let Some(handle) = scope::lookup(&flow.scopes, &name) {
        flow.calls.obscure(&scope::transaction_ids(&handle));
    }
    scope::replace(
        &mut flow.scopes,
        &name,
        Handle::Value {
            id: super::origin::byte_start(expr),
        },
    );
}

/// In-place string changes on a tracked text either append known text
/// (`push_str`) or make the value opaque, mirroring `compound_assign`.
pub(super) fn string_mutation(flow: &mut Flow, call: &syn::ExprMethodCall) {
    if flow.probing {
        return;
    }
    let method = call.method.to_string();
    let append = method == "push_str" && call.args.len() == 1;
    if !append
        && !matches!(
            method.as_str(),
            "push" | "insert_str" | "insert" | "clear" | "truncate" | "replace_range"
        )
    {
        return;
    }
    let super::place::Place::Name(name) = super::place::peel_place(&call.receiver) else {
        return;
    };
    let name = name.to_string();
    let Some(Handle::Text(text)) = scope::lookup(&flow.scopes, &name) else {
        return;
    };
    if append {
        let mut text = text;
        let argument = call.args.first().expect("push_str has one argument");
        text.append(super::text::expression(&flow.scopes, argument));
        scope::replace(&mut flow.scopes, &name, Handle::Text(text));
    } else {
        scope::replace(
            &mut flow.scopes,
            &name,
            Handle::Value {
                id: super::origin::byte_start(call),
            },
        );
    }
}

/// A mutable borrow of a tracked text can change it out of sight, so the text
/// goes opaque rather than rules checking a stale prefix.
pub(super) fn mutable_borrow(flow: &mut Flow, expr: &Expr) {
    if flow.probing {
        return;
    }
    match super::place::peel_place(expr) {
        super::place::Place::Name(name) => {
            let name = name.to_string();
            if matches!(scope::lookup(&flow.scopes, &name), Some(Handle::Text(_))) {
                scope::replace(
                    &mut flow.scopes,
                    &name,
                    Handle::Value {
                        id: super::origin::byte_start(expr),
                    },
                );
            }
        }
        super::place::Place::Reborrow(inner) => mutable_borrow(flow, inner),
        super::place::Place::Other => {}
    }
}

fn checkpoint(flow: &Flow) -> Checkpoint {
    Checkpoint {
        scopes: flow.scopes.clone(),
        dead: flow.dead,
        may_exit: flow.may_exit,
    }
}

fn restore(flow: &mut Flow, saved: &Checkpoint) {
    flow.scopes.clone_from(&saved.scopes);
    flow.dead = saved.dead;
    flow.may_exit = saved.may_exit;
}

fn merged(left: &Checkpoint, right: &Checkpoint) -> Checkpoint {
    let left_live = !left.dead;
    let right_live = !right.dead;
    Checkpoint {
        scopes: match (left_live, right_live) {
            (true, false) => left.scopes.clone(),
            (false, true) => right.scopes.clone(),
            (false, false) => left.scopes.clone(),
            (true, true) => super::join::stacks(&left.scopes, &right.scopes),
        },
        dead: left.dead && right.dead,
        may_exit: left.may_exit || right.may_exit || left_live != right_live,
    }
}

pub(super) fn invoked(flow: &mut Flow, closure: &syn::ExprClosure) {
    flow.locals
        .push(crate::prepared::rust_sql::bindings::Bindings::closure(
            closure,
        ));
    let names = closure.inputs.iter().flat_map(super::mutations::bindings);
    flow.scopes
        .push(names.map(|name| (name, Handle::Unknown)).collect());
    flow.run_body(|flow| flow.visit_expr(&closure.body));
    flow.scopes.pop();
    flow.locals.pop();
}

pub(super) fn is_compound(op: &BinOp) -> bool {
    matches!(
        op,
        BinOp::AddAssign(_)
            | BinOp::SubAssign(_)
            | BinOp::MulAssign(_)
            | BinOp::DivAssign(_)
            | BinOp::RemAssign(_)
            | BinOp::BitAndAssign(_)
            | BinOp::BitOrAssign(_)
            | BinOp::BitXorAssign(_)
            | BinOp::ShlAssign(_)
            | BinOp::ShrAssign(_)
    )
}
