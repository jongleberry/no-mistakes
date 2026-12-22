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
        Stmt::Expr(Expr::Assign(assign), _) => {
            let Some(name) = path_ident(&assign.left) else {
                return invalidate(scopes, statement);
            };
            let handle = text_handle(scopes, &assign.right, bindings, locals);
            super::scope::replace(scopes, &name, handle);
        }
        Stmt::Expr(Expr::If(if_expr), _) => evaluate_if(scopes, if_expr, bindings, locals),
        Stmt::Expr(Expr::Match(matched), _) => {
            // Each arm is a branch; a non-diverging arm joins its assignments.
            let before = scopes.to_vec();
            let mut joined: Option<Vec<BTreeMap<String, super::scope::Handle>>> = None;
            let mut covers_all = false;
            for arm in &matched.arms {
                if matches!(arm.pat, syn::Pat::Wild(_)) {
                    covers_all = true;
                }
                let mut arm_scopes = before.clone();
                if let Expr::Block(arm_block) = arm.body.as_ref() {
                    block(&mut arm_scopes, &arm_block.block, bindings, locals);
                }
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
        Stmt::Expr(Expr::While(whiling), _) => {
            // The body may run any number of times: joining one pass with the
            // incoming scopes keeps every assignment it can make.
            let before = scopes.to_vec();
            let mut body_scopes = before.clone();
            block(&mut body_scopes, &whiling.body, bindings, locals);
            let joined = super::join::stacks(&before, &body_scopes);
            replace_scopes(scopes, joined);
        }
        Stmt::Expr(Expr::Loop(looping), _) => {
            let before = scopes.to_vec();
            let mut body_scopes = before.clone();
            block(&mut body_scopes, &looping.body, bindings, locals);
            let joined = super::join::stacks(&before, &body_scopes);
            replace_scopes(scopes, joined);
        }
        Stmt::Expr(Expr::ForLoop(looping), _) => {
            let before = scopes.to_vec();
            let mut body_scopes = before.clone();
            block(&mut body_scopes, &looping.body, bindings, locals);
            let joined = super::join::stacks(&before, &body_scopes);
            replace_scopes(scopes, joined);
        }
        _ => invalidate(scopes, statement),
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
    let mut then_scopes = before.clone();
    block(&mut then_scopes, &if_expr.then_branch, bindings, locals);
    let joined = match &if_expr.else_branch {
        Some((_, else_expr)) => {
            let mut else_scopes = before.clone();
            match else_expr.as_ref() {
                Expr::Block(else_block) => {
                    block(&mut else_scopes, &else_block.block, bindings, locals);
                }
                Expr::If(nested) => evaluate_if(&mut else_scopes, nested, bindings, locals),
                _ => {}
            }
            super::join::stacks(&then_scopes, &else_scopes)
        }
        None => super::join::stacks(&before, &then_scopes),
    };
    replace_scopes(scopes, joined);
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
    for name in names.iter() {
        super::scope::insert(scopes, &name.to_string(), super::scope::Handle::Unknown);
    }
}
