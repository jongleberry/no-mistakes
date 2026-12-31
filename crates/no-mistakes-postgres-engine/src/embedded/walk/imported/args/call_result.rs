//! Calls of imported functions used as helper-call arguments.

use super::super::ScopeVisitor;
use crate::embedded::helpers::SiteArg;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};

/// The result of a direct call of an imported function. The exporting module
/// is the only place that can read the function's return, so the projection
/// settles this marker. A qualifying `.includes("…")` call instead yields
/// an opaque condition. Other calls keep their fail-closed reading.
pub(super) fn value(visitor: &ScopeVisitor<'_>, call: &CallExpression<'_>) -> Option<SiteArg> {
    if membership(visitor, call) {
        return Some(SiteArg::Hidden);
    }
    if call.optional {
        return None;
    }
    let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    let local = callee.name.as_str();
    if !super::holders::import_referenced(visitor, local)
        || visitor.functions.imported_sql_tags().contains(local)
    {
        return None;
    }
    let args = match super::classify(visitor, call) {
        // A namespace property has no standalone import binding to settle.
        // Preserve that uncertainty instead of forwarding a scalar marker.
        Some((args, _))
            if !super::super::imported_arg::passes_import(call, &|name| {
                visitor.constant_namespaces.contains(name) && !visitor.shadowed_locally(name)
            }) =>
        {
            args
        }
        _ => vec![SiteArg::Hidden; call.arguments.len()],
    };
    Some(SiteArg::ImportedCall((local.to_string(), args).into()))
}

// A membership test with a literal needle passes no builders. Keep its
// result opaque: a helper can branch on it but cannot append it as text.
pub(super) fn membership(visitor: &ScopeVisitor<'_>, call: &CallExpression<'_>) -> bool {
    crate::embedded::helpers::program::lower::membership_receiver(call, true)
        .and_then(|name| visitor.lookup(name))
        .is_some_and(|binding| {
            !binding.sql_builder
                && binding.variants.is_none_or(|values| {
                    matches!(values.as_slice(), [value]
                        if visitor.imported_sites.borrow().is_projected_field(&value.sql))
                })
        })
}
