//! Statements before the returned query count for its SQL text exactly as they
//! already do for its binds. A plain reassignment takes its new value, a
//! rebinding through a match over literals takes those values, and anything
//! else that writes a name makes that name opaque.

use super::helpers::path_ident;
use std::collections::BTreeMap;
use syn::{Expr, Stmt};

pub(super) fn evaluate(
    scopes: &mut [BTreeMap<String, super::scope::Handle>],
    statement: &Stmt,
    bindings: &crate::prepared::rust_sql::bindings::Bindings,
    locals: &[crate::prepared::rust_sql::bindings::Bindings],
) {
    match statement {
        Stmt::Local(local) => {
            let Some(name) = super::scope::pat_ident(&local.pat) else {
                return invalidate(scopes, statement);
            };
            let Some(init) = &local.init else {
                return invalidate(scopes, statement);
            };
            let name = name.to_string();
            super::scope::insert(
                scopes,
                &name,
                text_handle(scopes, &init.expr, bindings, locals),
            );
        }
        Stmt::Expr(expr, _) => evaluate_expr(scopes, expr, bindings, locals),
        _ => invalidate(scopes, statement),
    }
}

// One expression run as a statement: bare match arms take this path too, so
// both see the same assignments, branches and invalidation.
fn evaluate_expr(
    scopes: &mut [BTreeMap<String, super::scope::Handle>],
    expr: &Expr,
    bindings: &crate::prepared::rust_sql::bindings::Bindings,
    locals: &[crate::prepared::rust_sql::bindings::Bindings],
) {
    match expr {
        Expr::Assign(assign) => {
            let Some(name) = path_ident(&assign.left) else {
                return invalidate_expr(scopes, expr);
            };
            let handle = text_handle(scopes, &assign.right, bindings, locals);
            super::scope::replace(scopes, &name, handle);
        }
        Expr::Binary(binary)
            if super::compound::mutate_compound(scopes, bindings, locals, binary) => {}
        Expr::If(if_expr) => evaluate_if(scopes, if_expr, bindings, locals),
        Expr::Match(matched) => {
            // Each arm is a branch; a non-diverging arm joins its assignments.
            let before = scopes.to_vec();
            let mut joined: Option<Vec<BTreeMap<String, super::scope::Handle>>> = None;
            let mut covers_all = false;
            for arm in &matched.arms {
                if matches!(arm.pat, syn::Pat::Wild(_)) {
                    covers_all = true;
                }
                let arm_scopes = child(&before, |scopes| {
                    super::scope::bind_pattern(scopes, &arm.pat);
                    if let Expr::Block(arm_block) = arm.body.as_ref() {
                        block(scopes, &arm_block.block, bindings, locals);
                    } else {
                        evaluate_expr(scopes, &arm.body, bindings, locals);
                    }
                });
                joined = Some(match joined {
                    None => arm_scopes,
                    Some(so_far) => super::join::stacks(&so_far, &arm_scopes),
                });
            }
            if let Some(joined) = joined {
                let joined = if covers_all {
                    joined
                } else {
                    super::join::stacks(&before, &joined)
                };
                replace_scopes(scopes, joined);
            }
        }
        Expr::While(whiling) => evaluate_loop(scopes, &whiling.body, bindings, locals),
        Expr::Loop(looping) => evaluate_loop(scopes, &looping.body, bindings, locals),
        Expr::ForLoop(looping) => evaluate_loop(scopes, &looping.body, bindings, locals),
        Expr::MethodCall(call)
            if super::text_mutation::mutate_string(scopes, bindings, locals, call) => {}
        _ => invalidate_expr(scopes, expr),
    }
}

// Both sides run in a copy of the incoming scopes; the join keeps every
// composition a branch can produce.
fn evaluate_if(
    scopes: &mut [BTreeMap<String, super::scope::Handle>],
    if_expr: &syn::ExprIf,
    bindings: &crate::prepared::rust_sql::bindings::Bindings,
    locals: &[crate::prepared::rust_sql::bindings::Bindings],
) {
    let before = scopes.to_vec();
    let then_scopes = child(&before, |scopes| {
        for pattern in super::scope::let_patterns(&if_expr.cond) {
            super::scope::bind_pattern(scopes, pattern);
        }
        block(scopes, &if_expr.then_branch, bindings, locals);
    });
    let joined = match &if_expr.else_branch {
        Some((_, else_expr)) => {
            let else_scopes = child(&before, |scopes| match else_expr.as_ref() {
                Expr::Block(else_block) => {
                    block(scopes, &else_block.block, bindings, locals);
                }
                Expr::If(nested) => evaluate_if(scopes, nested, bindings, locals),
                _ => {}
            });
            super::join::stacks(&then_scopes, &else_scopes)
        }
        None => super::join::stacks(&before, &then_scopes),
    };
    replace_scopes(scopes, joined);
}

// A loop body may run any number of times: joining one pass with the
// incoming scopes keeps every assignment it can make.
fn evaluate_loop(
    scopes: &mut [BTreeMap<String, super::scope::Handle>],
    body: &syn::Block,
    bindings: &crate::prepared::rust_sql::bindings::Bindings,
    locals: &[crate::prepared::rust_sql::bindings::Bindings],
) {
    let before = scopes.to_vec();
    let body_scopes = child(&before, |scopes| block(scopes, body, bindings, locals));
    replace_scopes(scopes, super::join::stacks(&before, &body_scopes));
}

// One body in a child scope: its `let` bindings shadow inside the branch and
// drop with the frame, while an assignment writes through to the outer name.
fn child(
    before: &[BTreeMap<String, super::scope::Handle>],
    run: impl FnOnce(&mut Vec<BTreeMap<String, super::scope::Handle>>),
) -> Vec<BTreeMap<String, super::scope::Handle>> {
    let mut scopes = before.to_vec();
    scopes.push(BTreeMap::new());
    run(&mut scopes);
    scopes.pop();
    scopes
}

fn block(
    scopes: &mut [BTreeMap<String, super::scope::Handle>],
    body: &syn::Block,
    bindings: &crate::prepared::rust_sql::bindings::Bindings,
    locals: &[crate::prepared::rust_sql::bindings::Bindings],
) {
    for statement in &body.stmts {
        evaluate(scopes, statement, bindings, locals);
    }
}

fn replace_scopes(
    scopes: &mut [BTreeMap<String, super::scope::Handle>],
    joined: Vec<BTreeMap<String, super::scope::Handle>>,
) {
    let len = scopes.len().min(joined.len());
    for (index, scope) in joined.into_iter().enumerate().take(len) {
        scopes[index] = scope;
    }
}

fn text_handle(
    scopes: &[BTreeMap<String, super::scope::Handle>],
    expr: &Expr,
    bindings: &crate::prepared::rust_sql::bindings::Bindings,
    locals: &[crate::prepared::rust_sql::bindings::Bindings],
) -> super::scope::Handle {
    if let Some(name) = path_ident(expr) {
        if let Some(handle) = super::scope::lookup(scopes, &name) {
            return handle;
        }
    }
    if let Some((id, text)) = super::text::composition(scopes, expr, bindings, locals) {
        return super::scope::Handle::Text {
            id: id.or(Some(super::origin::byte_start(expr))),
            text,
        };
    }
    super::scope::Handle::Unknown
}

fn invalidate(scopes: &mut [BTreeMap<String, super::scope::Handle>], statement: &Stmt) {
    let mut names = super::mutations::Names::default();
    names.preceding(statement);
    invalidate_names(scopes, &names, statement);
}

fn invalidate_expr(scopes: &mut [BTreeMap<String, super::scope::Handle>], expr: &Expr) {
    let mut names = super::mutations::Names::default();
    names.preceding_expr(expr);
    // An expression mutates names that already exist: the write belongs to the
    // frame that owns the name, so it survives the branch's dropped frame.
    for name in names.iter() {
        super::scope::replace(scopes, &name.to_string(), super::scope::Handle::Unknown);
    }
}

fn invalidate_names(
    scopes: &mut [BTreeMap<String, super::scope::Handle>],
    names: &super::mutations::Names,
    statement: &Stmt,
) {
    // A name the statement itself binds shadows in the current frame; any
    // other mutated name writes through to the frame that owns it.
    let bound: std::collections::BTreeSet<String> = match statement {
        Stmt::Local(local) => super::mutations::bindings(&local.pat),
        _ => std::collections::BTreeSet::new(),
    };
    for name in names.iter() {
        if bound.contains(name.as_str()) {
            super::scope::insert(scopes, &name.to_string(), super::scope::Handle::Unknown);
        } else {
            super::scope::replace(scopes, &name.to_string(), super::scope::Handle::Unknown);
        }
    }
}
