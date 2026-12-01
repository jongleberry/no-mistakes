use crate::embedded::{helpers::sentinel, CallSqlFragment, CallSqlPrefixEnd};

pub(super) fn push_clean(
    out: &mut Vec<CallSqlFragment>,
    sql: String,
    line: u32,
    span: (u32, u32),
    context_sql: Option<&str>,
    append_site: Option<u32>,
) {
    if sql.trim().is_empty() || sql.contains('\0') || sentinel::contains(&sql) {
        return;
    }
    out.push(CallSqlFragment {
        sql,
        line,
        span,
        context_sql: context_sql.map(str::to_string),
        append_site,
        deferred_append: false,
        assembly: Default::default(),
        source_origins: Default::default(),
        preceding_tokens: None,
        append_owner: None,
    });
}

pub(super) fn preceding_tokens(context: Option<&str>, alternatives: &[String]) -> CallSqlPrefixEnd {
    let context = context.unwrap_or_default();
    let mut states = alternatives.iter().map(|prefix| {
        if context.len() + prefix.len() > super::super::MAX_PREFIX_BYTES {
            return CallSqlPrefixEnd::Unclosed;
        }
        CallSqlPrefixEnd::from_sql(&format!("{context}{prefix}"))
    });
    let first = states.next().unwrap_or(CallSqlPrefixEnd::Unclosed);
    if states.all(|state| state == first) {
        if first == CallSqlPrefixEnd::TokenBoundary
            && alternatives
                .iter()
                .all(|prefix| prefix.ends_with(|character: char| character.is_ascii_whitespace()))
        {
            CallSqlPrefixEnd::WhitespaceBoundary
        } else {
            first
        }
    } else {
        CallSqlPrefixEnd::Unclosed
    }
}

pub(super) fn fill_literal_origins(
    visitor: &super::super::super::ScopeVisitor<'_>,
    expression: &oxc_ast::ast::Expression<'_>,
    fragments: &mut [CallSqlFragment],
) {
    use oxc_span::GetSpan;
    let span = expression.span();
    for fragment in fragments.iter_mut().filter(|fragment| {
        fragment.span == (span.start, span.end) && fragment.source_origins.is_empty()
    }) {
        fragment.source_origins = literal_origins(visitor, expression, &fragment.sql);
    }
}

pub(super) fn literal_origins(
    visitor: &super::super::super::ScopeVisitor<'_>,
    leaf: &oxc_ast::ast::Expression<'_>,
    sql: &str,
) -> crate::embedded::SqlByteOrigins {
    use oxc_ast::ast::Expression;
    let complete_literal = match leaf {
        Expression::StringLiteral(_) => true,
        Expression::TemplateLiteral(template) => template.expressions.is_empty(),
        Expression::TaggedTemplateExpression(tagged) => tagged.quasi.expressions.is_empty(),
        Expression::Identifier(_) => false,
        _ => return Default::default(),
    };
    if complete_literal && crate::embedded::unpublished_sql_text(leaf).as_deref() == Some(sql) {
        return crate::embedded::source_positions::origins::expression(leaf, visitor.source, sql)
            .into();
    }
    super::super::super::resolve::exact_origins::matching_origins(visitor, leaf, sql)
        .filter(|origins| origins.len() == sql.len())
        .map(crate::embedded::SqlByteOrigins::from)
        .unwrap_or_default()
}
