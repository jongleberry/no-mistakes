//! Literal-only compositions: matches over literals and if/else tails.
use super::analyze::peel;
use super::{Part, Source, Text};
use syn::{Expr, ExprLit, Lit};

/// An if/else block composes only when it is a single tail expression; any
/// statement series is opaque.
pub(super) fn block_tail(block: &syn::Block) -> Option<&Expr> {
    if block.stmts.len() != 1 {
        return None;
    }
    match block.stmts.last()? {
        syn::Stmt::Expr(expr, None) => Some(expr),
        _ => None,
    }
}

/// A match whose non-diverging arms all produce string literals is bounded:
/// one literal inline when every arm agrees, otherwise a single opaque hole.
/// Any other arm body makes the whole value opaque.
pub(super) fn match_literals(matched: &syn::ExprMatch) -> Text {
    let mut values = Vec::new();
    for arm in &matched.arms {
        if diverges(&arm.body) {
            continue;
        }
        match peel(&arm.body) {
            Expr::Lit(ExprLit {
                lit: Lit::Str(literal),
                ..
            }) => values.push(literal.value()),
            _ => return Text::unknown(),
        }
    }
    if values.is_empty() {
        return Text::unknown();
    }
    if values.iter().all(|value| value == &values[0]) {
        return Text::literal(&values[0]);
    }
    Text::from_parts(vec![Part::Hole(Source::Unknown)])
}

fn diverges(expr: &Expr) -> bool {
    match peel(expr) {
        Expr::Macro(invocation) => invocation.mac.path.segments.last().is_some_and(|segment| {
            matches!(
                segment.ident.to_string().as_str(),
                "panic" | "unreachable" | "todo" | "unimplemented"
            )
        }),
        Expr::Return(_) | Expr::Break(_) | Expr::Continue(_) => true,
        _ => false,
    }
}
