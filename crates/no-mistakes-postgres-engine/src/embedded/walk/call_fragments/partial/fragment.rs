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
        first
    } else {
        CallSqlPrefixEnd::Unclosed
    }
}

pub(super) fn literal_origins(
    leaf: &oxc_ast::ast::Expression<'_>,
    source: &str,
    sql: &str,
) -> crate::embedded::SqlByteOrigins {
    use oxc_ast::ast::Expression;
    let complete_literal = match leaf {
        Expression::StringLiteral(_) => true,
        Expression::TemplateLiteral(template) => template.expressions.is_empty(),
        Expression::TaggedTemplateExpression(tagged) => tagged.quasi.expressions.is_empty(),
        _ => false,
    };
    if complete_literal && crate::embedded::unpublished_sql_text(leaf).as_deref() == Some(sql) {
        crate::embedded::source_positions::origins::expression(leaf, source, sql).into()
    } else {
        Default::default()
    }
}
