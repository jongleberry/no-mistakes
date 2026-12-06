use super::{ident_key, unwrap_expr, visit_child_exprs};
use sqlparser::ast::{AccessExpr, Expr, Ident, Subscript};

/// Lowercased identifiers referenced anywhere under `expr`.
pub fn collect_ident_names(expr: &Expr) -> Vec<String> {
    collect_names(expr, |ident| ident.value.to_ascii_lowercase())
}

/// PostgreSQL column identities referenced in an expression.
pub fn collect_column_identities(expr: &Expr) -> Vec<String> {
    collect_names(expr, ident_key)
}

fn collect_names(expr: &Expr, key: fn(&Ident) -> String) -> Vec<String> {
    let mut names = Vec::new();
    collect_idents(expr, &mut names, key);
    names.sort();
    names.dedup();
    names
}

fn collect_idents(expr: &Expr, names: &mut Vec<String>, key: fn(&Ident) -> String) {
    match unwrap_expr(expr) {
        Expr::Identifier(ident) => names.push(key(ident)),
        Expr::CompoundIdentifier(parts) => {
            if let Some(ident) = parts.last() {
                names.push(key(ident));
            }
        }
        Expr::CompoundFieldAccess { root, access_chain } => {
            collect_idents(root, names, key);
            for access in access_chain {
                if let AccessExpr::Subscript(subscript) = access {
                    collect_subscript(subscript, names, key);
                }
            }
        }
        other => visit_child_exprs(other, &mut |child| collect_idents(child, names, key)),
    }
}

fn collect_subscript(subscript: &Subscript, names: &mut Vec<String>, key: fn(&Ident) -> String) {
    match subscript {
        Subscript::Index { index } => collect_idents(index, names, key),
        Subscript::Slice {
            lower_bound,
            upper_bound,
            stride,
        } => {
            for bound in [lower_bound, upper_bound, stride].into_iter().flatten() {
                collect_idents(bound, names, key);
            }
        }
    }
}
