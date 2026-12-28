//! SQL fragments handed to helper calls as values.

use super::super::super::resolve::compose::{builder_binding_recovered, static_fragment};
use super::super::super::resolve::functions::provenance::RecoveredSql;
use super::super::super::ScopeVisitor;
use crate::embedded::helpers::{sentinel, FragmentArg, SiteArg};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

/// A fragment whose text is known here, given to a helper to read.
pub(super) fn fragment(visitor: &ScopeVisitor<'_>, expression: &Expression<'_>) -> Option<SiteArg> {
    match unwrap_ts_wrappers(expression) {
        Expression::Identifier(ident) => named_fragment(visitor, ident.name.as_str()),
        Expression::TaggedTemplateExpression(_) => complete(RecoveredSql::literal(
            expression,
            visitor.source,
            static_fragment(expression, visitor)?,
        )),
        _ => None,
    }
}

pub(in crate::embedded::walk) fn named_fragment(
    visitor: &ScopeVisitor<'_>,
    name: &str,
) -> Option<SiteArg> {
    // A later iteration or another function may append to it first.
    if !super::is_builder(visitor, name)
        || visitor.loop_depth > 0
        || visitor.append_crosses_function(name)
    {
        return None;
    }
    complete(builder_binding_recovered(name, visitor)?)
}

/// Only text already complete can be read: nothing fills a hole in here.
fn complete(sql: RecoveredSql) -> Option<SiteArg> {
    (!sentinel::contains(&sql.sql)).then(|| SiteArg::Fragment(FragmentArg(Box::new(sql))))
}
