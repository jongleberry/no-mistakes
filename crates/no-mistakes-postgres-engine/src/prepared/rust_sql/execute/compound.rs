//! Compound assignment: `+=` appends to tracked text with a new identity.

use super::scope::{self, Handle};
use super::Flow;
use syn::{BinOp, Expr, ExprBinary};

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
    // `+=` on a tracked text appends like `push_str`; every other compound
    // operator makes the value opaque.
    if matches!(expr.op, BinOp::AddAssign(_)) {
        if let Some(Handle::Text { text, .. }) = scope::lookup(&flow.scopes, &name) {
            let mut text = text;
            text.append(super::text::expression(
                &flow.scopes,
                &expr.right,
                &flow.bindings,
                &flow.locals,
            ));
            // `+=` rebinds the local to a changed value: a new identity.
            // `push_str` mutates in place and keeps it.
            scope::replace(
                &mut flow.scopes,
                &name,
                Handle::Text {
                    id: Some(super::origin::byte_start(expr)),
                    text,
                },
            );
            return;
        }
    }
    scope::replace(
        &mut flow.scopes,
        &name,
        Handle::Value {
            id: super::origin::byte_start(expr),
        },
    );
}

/// The scope-level half of `compound_assign`, shared with the helper prelude
/// evaluator: true when the expression is a compound assignment to a plain
/// name, after writing the append or the opaque value through to its frame.
pub(super) fn mutate_compound(
    scopes: &mut [std::collections::BTreeMap<String, Handle>],
    bindings: &crate::prepared::rust_sql::bindings::Bindings,
    locals: &[crate::prepared::rust_sql::bindings::Bindings],
    expr: &ExprBinary,
) -> bool {
    if !is_compound(&expr.op) {
        return false;
    }
    let Expr::Path(path) = &*expr.left else {
        return false;
    };
    let Some(name) = path.path.get_ident() else {
        return false;
    };
    let name = name.to_string();
    if matches!(expr.op, BinOp::AddAssign(_)) {
        if let Some(Handle::Text { text, .. }) = scope::lookup(scopes, &name) {
            let mut text = text;
            text.append(super::text::expression(
                scopes,
                &expr.right,
                bindings,
                locals,
            ));
            scope::replace(
                scopes,
                &name,
                Handle::Text {
                    id: Some(super::origin::byte_start(expr)),
                    text,
                },
            );
            return true;
        }
    }
    scope::replace(
        scopes,
        &name,
        Handle::Value {
            id: super::origin::byte_start(expr),
        },
    );
    true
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
