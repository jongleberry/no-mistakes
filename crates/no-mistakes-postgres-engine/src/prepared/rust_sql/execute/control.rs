//! Joins bindings across branches and keeps deferred or looping writes conditional.

use super::scope::{self, Handle};
use super::Flow;
use std::collections::{BTreeMap, BTreeSet};
use syn::visit::Visit;
use syn::{BinOp, Expr, ExprBinary, ExprIf};

struct Checkpoint {
    scopes: Vec<BTreeMap<String, Handle>>,
    dead: bool,
    may_exit: bool,
}

pub(super) fn visit_if(flow: &mut Flow, expr: &ExprIf) {
    let saved = checkpoint(flow);
    flow.nested(|flow| flow.visit_expr(&expr.cond));
    keep_exit(flow, &saved);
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
    merge(flow, &then_branch, &else_branch);
}

pub(super) fn isolate(flow: &mut Flow, visit: impl FnOnce(&mut Flow)) {
    let saved = checkpoint(flow);
    flow.nested(visit);
    let may_exit = flow.may_exit || (flow.dead && !saved.dead);
    restore(flow, &saved);
    flow.may_exit = may_exit;
}

pub(super) fn compound_assign(flow: &mut Flow, expr: &ExprBinary) {
    if !is_compound(&expr.op) {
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
        super::prove::obscure(flow.calls, &scope::transaction_ids(&handle));
    }
    scope::replace(
        &mut flow.scopes,
        &name,
        Handle::Value {
            id: super::origin::byte_start(expr),
        },
    );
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

fn keep_exit(flow: &mut Flow, saved: &Checkpoint) {
    let may_exit = flow.may_exit || (flow.dead && !saved.dead);
    restore(flow, saved);
    flow.may_exit = may_exit;
}

fn merge(flow: &mut Flow, then_branch: &Checkpoint, else_branch: &Checkpoint) {
    let then_live = !then_branch.dead;
    let else_live = !else_branch.dead;
    flow.dead = then_branch.dead && else_branch.dead;
    flow.may_exit = then_branch.may_exit || else_branch.may_exit || then_live != else_live;
    flow.scopes = match (then_live, else_live) {
        (true, false) => then_branch.scopes.clone(),
        (false, true) => else_branch.scopes.clone(),
        (false, false) => then_branch.scopes.clone(),
        (true, true) => join_scopes(&then_branch.scopes, &else_branch.scopes),
    };
}

fn join_scopes(
    left: &[BTreeMap<String, Handle>],
    right: &[BTreeMap<String, Handle>],
) -> Vec<BTreeMap<String, Handle>> {
    let len = left.len().min(right.len());
    (0..len)
        .map(|index| join_level(&left[index], &right[index]))
        .collect()
}

fn join_level(
    left: &BTreeMap<String, Handle>,
    right: &BTreeMap<String, Handle>,
) -> BTreeMap<String, Handle> {
    let mut joined = BTreeMap::new();
    let names: BTreeSet<&String> = left.keys().chain(right.keys()).collect();
    for name in names {
        match (left.get(name), right.get(name)) {
            (Some(before), Some(after)) if before == after => {
                joined.insert(name.clone(), before.clone());
            }
            (before, after) => {
                if let Some(handle) = ambiguous(before, after) {
                    joined.insert(name.clone(), handle);
                }
            }
        }
    }
    joined
}

fn ambiguous(left: Option<&Handle>, right: Option<&Handle>) -> Option<Handle> {
    let mut ids = Vec::new();
    if let Some(handle) = left {
        ids.extend(scope::transaction_ids(handle));
    }
    if let Some(handle) = right {
        ids.extend(scope::transaction_ids(handle));
    }
    ids.sort_unstable();
    ids.dedup();
    (!ids.is_empty()).then_some(Handle::Ambiguous { ids })
}

fn is_compound(op: &BinOp) -> bool {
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
