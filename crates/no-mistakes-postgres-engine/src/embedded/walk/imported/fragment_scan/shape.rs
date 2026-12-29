//! The syntactic shape test for values that may be SQL fragments.

use crate::embedded::tags::fragments::{holds_fragment, Read};
use crate::embedded::walk::imported::imported_arg::any_value;
use crate::embedded::walk::resolve::compose::tag_shadowed;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

/// Whether the expression is, holds or may be a fragment. Besides the shapes
/// [`holds_fragment`] knows, an object property, array element or conditional
/// arm may be an alias or call of an imported name, which the per-file scan
/// cannot follow and therefore must not bind either.
pub(in crate::embedded::walk) fn may_be_fragment(
    visitor: &ScopeVisitor<'_>,
    init: &Expression<'_>,
) -> bool {
    any_value(init, &|value| {
        holds_fragment(
            value,
            false,
            &mut |shadowed| tag_shadowed(shadowed, visitor),
            visitor.functions.imported_sql_tags(),
        ) || imported_shape(visitor, value)
    })
}

/// An alias or a call of an imported name may stand for a fragment another
/// module wrote; the per-file scan cannot follow it, so the importer must not
/// bind the export either.
fn imported_shape(visitor: &ScopeVisitor<'_>, init: &Expression<'_>) -> bool {
    let value = match unwrap_ts_wrappers(init) {
        Expression::CallExpression(call) => &call.callee,
        other => other,
    };
    Read::of(value).is_some_and(|read| {
        let name = read.root.name.as_str();
        !visitor.shadowed_locally(name)
            && (visitor.imported_names.contains(name) || visitor.constant_namespaces.contains(name))
    })
}
