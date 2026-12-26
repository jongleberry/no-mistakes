//! Checks whether an expression-position `include!` fragment holds only
//! static literal data with no attributes, macros, calls, or executable code.
use super::fixture_paths::normalize_fixture_literal;
use syn::{Expr, Lit, UnOp};

/// Returns `Some(fixture_refs)` when `source` parses completely as a pure
/// literal expression, or `None` for anything malformed or unproven.
pub(in super::super) fn collect_literal_fragment_refs(source: &str) -> Option<Vec<String>> {
    let expr = syn::parse_str::<Expr>(source).ok()?;
    let mut refs = Vec::new();
    is_literal_expr(&expr, &mut refs).then(|| {
        refs.sort_unstable();
        refs.dedup();
        refs
    })
}

fn is_literal_expr(expr: &Expr, refs: &mut Vec<String>) -> bool {
    match expr {
        Expr::Lit(lit) => {
            if !lit.attrs.is_empty() {
                return false;
            }
            match &lit.lit {
                Lit::Str(s) => {
                    if let Some(norm) = normalize_fixture_literal(&s.value()) {
                        refs.push(format!("repo:{norm}"));
                    }
                    true
                }
                Lit::ByteStr(_)
                | Lit::CStr(_)
                | Lit::Byte(_)
                | Lit::Char(_)
                | Lit::Int(_)
                | Lit::Float(_)
                | Lit::Bool(_) => true,
                Lit::Verbatim(_) => false,
                _ => false,
            }
        }
        Expr::Array(array) => {
            array.attrs.is_empty() && array.elems.iter().all(|elem| is_literal_expr(elem, refs))
        }
        Expr::Tuple(tuple) => {
            tuple.attrs.is_empty() && tuple.elems.iter().all(|elem| is_literal_expr(elem, refs))
        }
        Expr::Repeat(repeat) => {
            repeat.attrs.is_empty()
                && is_literal_expr(&repeat.expr, refs)
                && is_int_lit(&repeat.len)
        }
        Expr::Reference(reference) => {
            reference.attrs.is_empty()
                && reference.mutability.is_none()
                && is_literal_expr(&reference.expr, refs)
        }
        Expr::Unary(unary) => {
            unary.attrs.is_empty()
                && matches!(unary.op, UnOp::Neg(_))
                && is_numeric_lit(&unary.expr)
        }
        Expr::Paren(paren) => paren.attrs.is_empty() && is_literal_expr(&paren.expr, refs),
        Expr::Group(group) => group.attrs.is_empty() && is_literal_expr(&group.expr, refs),
        _ => false,
    }
}

fn is_int_lit(expr: &Expr) -> bool {
    matches!(expr, Expr::Lit(lit) if lit.attrs.is_empty() && matches!(lit.lit, Lit::Int(_)))
}

fn is_numeric_lit(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::Lit(lit) if lit.attrs.is_empty() && matches!(lit.lit, Lit::Int(_) | Lit::Float(_))
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
