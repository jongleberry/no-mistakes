use crate::embedded::tags::{interpolating_untrusted_tag, quasi_text, SqlTagNames};
use crate::embedded::text::render_hole;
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
    constant_hole: &mut impl FnMut(&Expression<'_>) -> Option<String>,
    imported_sql_tags: &SqlTagNames,
) -> Option<String> {
    if interpolating_untrusted_tag(expr, is_shadowed, imported_sql_tags) {
        return None;
    }
    let sql = match unwrap_ts_wrappers(expr) {
        Expression::TaggedTemplateExpression(tagged)
            if !imported_sql_tags.parameterizes_all(&tagged.tag) =>
        {
            let use_raw = crate::embedded::tags::is_string_raw_tag_spelling(&tagged.tag);
            let mut out = String::new();
            for (index, quasi) in tagged.quasi.quasis.iter().enumerate() {
                if index > 0 {
                    let previous = quasi_text(&tagged.quasi.quasis[index - 1], use_raw);
                    let hole = &tagged.quasi.expressions[index - 1];
                    if let Some(piece) = constant_hole(hole) {
                        if previous.is_empty() && !out.is_empty() {
                            out.push(' ');
                        }
                        out.push_str(&piece);
                    } else if imported_sql_tags.is_imported_hole(hole) {
                        return None;
                    } else {
                        let rendered = render_hole(&previous, hole, index, &out, true);
                        if rendered.space {
                            out.push(' ');
                        }
                        out.push_str(&rendered.text);
                    }
                }
                out.push_str(&quasi_text(quasi, use_raw));
            }
            out
        }
        _ => unpublished_sql_text(expr)?,
    };
    Some(match unwrap_ts_wrappers(expr) {
        Expression::TaggedTemplateExpression(tagged)
            if imported_sql_tags.parameterizes_all(&tagged.tag) =>
        {
            crate::embedded::placeholders::parameterize_values(&sql)
        }
        _ => sql,
    })
}
