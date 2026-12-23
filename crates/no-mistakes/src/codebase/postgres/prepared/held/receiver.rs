//! What an awaited `acquire()` is called on.

use super::origins::{Origin, Origins};
use super::{awaited, name, unparen};
use syn::{Expr, ExprMethodCall, Member};

pub(super) enum Receiver {
    /// Not an acquisition, or one on a value proven not to be a pool.
    None,
    /// A local name the caller looks up among its pools.
    Binding(String),
    /// A field declared as a pool, by its written path.
    Field(String),
    Unresolved(String),
}

/// Binding a field or method result with `let` first gives the same answer.
pub(super) fn acquired_receiver(expr: &Expr, origins: &Origins) -> Receiver {
    let Some(Expr::MethodCall(call)) = awaited(expr) else {
        return Receiver::None;
    };
    if call.method != "acquire" || !call.args.is_empty() {
        return Receiver::None;
    }
    if let Some(binding) = name(&call.receiver) {
        return if origins.unknown_values.contains(&binding) {
            Receiver::Unresolved(binding)
        } else {
            Receiver::Binding(binding)
        };
    }
    match origins.field_access(&call.receiver) {
        Some((path, Origin::Pool)) => Receiver::Field(path),
        Some((_, Origin::Other)) => Receiver::None,
        _ if origins.is_permit(&call.receiver) => Receiver::None,
        Some((path, Origin::Unknown)) => Receiver::Unresolved(path),
        None => inline_receiver(call, origins).map_or(Receiver::None, Receiver::Unresolved),
    }
}

/// The written form of a method result, which this file cannot classify.
fn inline_receiver(call: &ExprMethodCall, origins: &Origins) -> Option<String> {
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
