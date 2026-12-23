//! An `acquire()` called directly on a field or a method result.

use super::origins::Origins;
use super::{awaited, unparen};
use syn::{Expr, Member};

/// The written receiver of an awaited `acquire()` on a field or method result
/// that this file cannot prove is a semaphore. Binding the same expression with
/// `let` first gives the same answer.
pub(super) fn inline_receiver(expr: &Expr, origins: &Origins) -> Option<String> {
    let Expr::MethodCall(call) = awaited(expr)? else {
        return None;
    };
    if call.method != "acquire" || !call.args.is_empty() || super::name(&call.receiver).is_some() {
        return None;
    }
    let mut receiver = unparen(&call.receiver);
    while let Expr::Reference(reference) = receiver {
        receiver = unparen(&reference.expr);
    }
    if !matches!(receiver, Expr::Field(_) | Expr::MethodCall(_)) || origins.is_permit(receiver) {
        return None;
    }
    Some(written(receiver))
}

fn written(expr: &Expr) -> String {
    match expr {
        Expr::Path(path) => path
            .path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>()
            .join("::"),
        Expr::Field(field) => {
            let member = match &field.member {
                Member::Named(member) => member.to_string(),
                Member::Unnamed(index) => index.index.to_string(),
            };
            format!("{}.{member}", written(&field.base))
        }
        Expr::MethodCall(call) => format!("{}.{}()", written(&call.receiver), call.method),
        Expr::Reference(reference) => written(&reference.expr),
        Expr::Paren(paren) => written(&paren.expr),
        _ => "_".into(),
    }
}
