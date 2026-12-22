//! Pattern bindings: every name a pattern binds becomes opaque in the scope
//! where it is visible, so a pattern reusing a parameter's name never reads
//! as the raw parameter.

use super::{insert, Handle};
use std::collections::BTreeMap;

pub fn bind_pattern(scopes: &mut [BTreeMap<String, Handle>], pattern: &syn::Pat) {
    for name in super::super::mutations::bindings(pattern) {
        insert(scopes, &name, Handle::Unknown);
    }
}

/// The scope stack with the pattern's names bound opaquely on top, for the
/// immutable-scope text analysis of one arm or branch body.
pub fn with_pattern(
    scopes: &[BTreeMap<String, Handle>],
    pattern: &syn::Pat,
) -> Vec<BTreeMap<String, Handle>> {
    let mut owned = scopes.to_vec();
    owned.push(
        super::super::mutations::bindings(pattern)
            .into_iter()
            .map(|name| (name, Handle::Unknown))
            .collect(),
    );
    owned
}

/// The patterns a condition's let bindings introduce (`if let A = x && let B
/// = y`): each is visible in the branch the condition gates.
pub fn let_patterns(expr: &syn::Expr) -> Vec<&syn::Pat> {
    match super::super::place::peel_paren(expr) {
        syn::Expr::Let(binding) => vec![&binding.pat],
        syn::Expr::Binary(binary) if matches!(binary.op, syn::BinOp::And(_)) => {
            let mut out = let_patterns(&binary.left);
            out.extend(let_patterns(&binary.right));
            out
        }
        _ => Vec::new(),
    }
}
