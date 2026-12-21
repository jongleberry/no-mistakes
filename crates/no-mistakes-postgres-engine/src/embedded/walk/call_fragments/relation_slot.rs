use super::super::ScopeVisitor;
use super::partial::closed_relation_names;
use super::trace::relation_prefixes;
use super::BuilderTrace;
use crate::embedded::helpers::sentinel;
use crate::embedded::CallSqlFragment;
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{CallExpression, Expression};

/// An append of a closed-union identifier into a relation slot yields one
/// fragment per relation. Returns false when the append is not that shape.
pub(super) fn push(
    visitor: &ScopeVisitor<'_>,
    state: &mut BuilderTrace,
    arg: &Expression<'_>,
    link: &CallExpression<'_>,
    out: &mut Vec<CallSqlFragment>,
) -> bool {
    let Some(ctx) = state
        .prefix
        .as_deref()
        .filter(|c| state.alt_prefixes.is_empty() && sentinel::in_relation_slot(c, c.len()))
    else {
        return false;
    };
    if !matches!(unwrap_ts_wrappers(arg), Expression::Identifier(_)) {
        return false;
    }
    let Some(rels) = closed_relation_names(visitor, arg) else {
        return false;
    };
    let link_line = byte_offset_to_line(visitor.source, link.span.start as usize);
    for rel in &rels {
        out.push(CallSqlFragment {
            sql: format!("{ctx}{rel}"),
            line: link_line,
            span: (link.span.start, link.span.start),
            context_sql: None,
            append_site: Some(link.span.start),
            deferred_append: false,
            assembly: Default::default(),
            source_origins: Default::default(),
            preceding_tokens: None,
            append_owner: None,
        });
    }
    (state.prefix, state.alt_prefixes) = relation_prefixes(ctx, &rels);
    true
}
