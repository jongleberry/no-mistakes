use crate::embedded::tags::{interpolating_untrusted_tag, SqlTagNames};
use crate::embedded::unpublished_sql_text;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, CallExpression, Expression};

pub(super) fn append_argument<'a>(call: &'a CallExpression<'a>) -> Option<&'a Expression<'a>> {
    match call.arguments.first()? {
        Argument::SpreadElement(_) => None,
        other => other.as_expression(),
    }
}

/// `name.append(..)` mutates the builder `name` in place and returns it, so a
/// bare name is never a copy to resolve as the chain's base.
pub(super) fn is_identifier(expr: &Expression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(expr), Expression::Identifier(_))
}

/// Recovers an already-selected template without a call-target lookup.
pub(in crate::embedded::walk::resolve) fn tagged_sql(
    expr: &Expression<'_>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    imported_sql_tags: &SqlTagNames,
) -> Option<String> {
    let imported_hole = matches!(
        unwrap_ts_wrappers(expr),
        Expression::TaggedTemplateExpression(tagged)
            if !imported_sql_tags.parameterizes_all(&tagged.tag)
                && imported_sql_tags.has_imported_hole(&tagged.quasi)
    );
    if imported_hole || interpolating_untrusted_tag(expr, is_shadowed, imported_sql_tags) {
        None
    } else {
        let sql = unpublished_sql_text(expr)?;
        Some(match unwrap_ts_wrappers(expr) {
            Expression::TaggedTemplateExpression(tagged)
                if imported_sql_tags.parameterizes_all(&tagged.tag) =>
            {
                crate::embedded::placeholders::parameterize_values(&sql)
            }
            _ => sql,
        })
    }
}
