use super::{literal_origins, placeholders};
use crate::embedded::{walk::ScopeVisitor, CallSqlFragment};
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;

pub(super) fn recover(
    visitor: &ScopeVisitor<'_>,
    sql: &str,
    pieces: &[(&Expression<'_>, usize)],
    append_site: Option<u32>,
) -> Option<Box<CallSqlFragment>> {
    let append_site = append_site?;
    if sql.trim().is_empty()
        || sql.len() > super::super::super::MAX_PREFIX_BYTES
        || placeholders::markers(sql).next().is_some()
        || !sql.ends_with(|c: char| c.is_ascii_whitespace() || matches!(c, ';' | ')'))
    {
        return None;
    }
    let start = pieces.first()?.0.span().start;
    let end = pieces.last()?.0.span().end;
    let mut origins = Vec::with_capacity(sql.len());
    let mut rest = sql;
    for (expr, len) in pieces {
        let (part, remaining) = rest.split_at(*len);
        let mapped = literal_origins(visitor, expr, part);
        origins.extend((0..part.len()).map(|index| mapped.get(index).unwrap_or(expr.span().start)));
        rest = remaining;
    }
    Some(Box::new(CallSqlFragment {
        sql: sql.to_owned(),
        line: byte_offset_to_line(visitor.source, start as usize),
        span: (start, end),
        context_sql: None,
        append_site: Some(append_site),
        deferred_append: false,
        assembly: Default::default(),
        source_origins: origins.into(),
        preceding_tokens: None,
        append_owner: None,
    }))
}
