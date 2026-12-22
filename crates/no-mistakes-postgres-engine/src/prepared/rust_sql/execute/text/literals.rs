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
/// Any other arm body composes arm-wise instead: each arm keeps its own
/// composition as an alternative, and an arm that does not compose adds the
/// unknown alternative — a proven origin in one arm is never erased by an
/// opaque sibling.
pub(super) fn match_literals(
    scopes: &[std::collections::BTreeMap<String, super::super::scope::Handle>],
    matched: &syn::ExprMatch,
    bindings: &crate::prepared::rust_sql::bindings::Bindings,
    locals: &[crate::prepared::rust_sql::bindings::Bindings],
) -> Text {
    let mut values = Vec::new();
    let mut literal_only = true;
    for arm in &matched.arms {
        if diverges(&arm.body) {
            continue;
        }
        match peel(&arm.body) {
            Expr::Lit(ExprLit {
                lit: Lit::Str(literal),
                ..
            }) => values.push(literal.value()),
            _ => {
                literal_only = false;
                break;
            }
        }
    }
    if literal_only {
        if values.is_empty() {
            return Text::unknown();
        }
        if values.iter().all(|value| value == &values[0]) {
            return Text::literal(&values[0]);
        }
        // Differing literal arms keep each literal as an alternative, as
        // if/else does. Above the alternative limit the match collapses to
        // one opaque hole rather than an incomplete entry: it is bounded.
        let mut distinct: Vec<&String> = Vec::new();
        for value in &values {
            if !distinct.contains(&value) {
                distinct.push(value);
            }
        }
        if distinct.len() > super::ALTERNATIVE_LIMIT {
            return Text::from_parts(vec![Part::Hole(Source::Unknown)]);
        }
        let mut out = Text::literal(distinct[0]);
        for value in &distinct[1..] {
            out.union(&Text::literal(value));
        }
        return out;
    }
    let mut out: Option<Text> = None;
    for arm in &matched.arms {
        if diverges(&arm.body) {
            continue;
        }
        let arm_scopes = super::super::scope::with_pattern(scopes, &arm.pat);
        let text = super::expression(&arm_scopes, &arm.body, bindings, locals);
        out = Some(match out {
            None => text,
            Some(mut union) => {
                union.union(&text);
                union
            }
        });
    }
    out.unwrap_or_else(Text::unknown)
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
