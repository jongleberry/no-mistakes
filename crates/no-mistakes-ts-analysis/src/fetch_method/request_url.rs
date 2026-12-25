use super::eval::BindingLookup;
use super::{slice_span, ConstRequestUrl};
use no_mistakes_ts_facts::ast::{self, js_literal};
use no_mistakes_ts_facts::syntax_helpers::{normalize_template, unwrap_ts_wrappers};
use oxc_ast::ast::{Argument, Expression, NewExpression};
use oxc_span::GetSpan;

pub(super) fn extract_const_request_url(
    new_expr: &NewExpression<'_>,
    source: &str,
    lookup: &mut dyn BindingLookup,
) -> Option<ConstRequestUrl> {
    let first = new_expr.arguments.first()?;
    if matches!(first, Argument::SpreadElement(_)) {
        return None;
    }
    let expr = unwrap_ts_wrappers(first.as_expression()?);
    match expr {
        Expression::StringLiteral(s) => Some(ConstRequestUrl::Literal(js_literal(s).into_owned())),
        Expression::TemplateLiteral(t) => Some(ConstRequestUrl::Template {
            text: ast::template_literal_text(t, source),
            raw_source: slice_span(source, first.span())
                .unwrap_or("dynamic")
                .to_string(),
            normalized: normalize_template(t),
            has_expressions: !t.expressions.is_empty(),
        }),
        Expression::NewExpression(url_new) => {
            extract_local_origin_url(url_new, |id| lookup.is_bound(id))
                .map(ConstRequestUrl::LocalOriginUrl)
        }
        _ => None,
    }
}

pub(crate) fn extract_local_origin_url(
    url_new: &NewExpression<'_>,
    mut is_bound: impl FnMut(&oxc_ast::ast::IdentifierReference<'_>) -> bool,
) -> Option<String> {
    let Expression::Identifier(callee) = unwrap_ts_wrappers(&url_new.callee) else {
        return None;
    };
    if callee.name != "URL" || is_bound(callee) {
        return None;
    }
    let base = unwrap_ts_wrappers(url_new.arguments.get(1)?.as_expression()?);
    let Expression::StaticMemberExpression(base_member) = base else {
        return None;
    };
    if base_member.property.name != "origin" {
        return None;
    }
    let local_base = match unwrap_ts_wrappers(&base_member.object) {
        Expression::Identifier(id) => id.name == "location" && !is_bound(id),
        Expression::StaticMemberExpression(m) if m.property.name == "location" => {
            matches!(unwrap_ts_wrappers(&m.object), Expression::Identifier(id)
                if id.name == "window" && !is_bound(id))
        }
        _ => false,
    };
    if !local_base {
        return None;
    }
    let first = unwrap_ts_wrappers(url_new.arguments.first()?.as_expression()?);
    let path = match first {
        Expression::StringLiteral(s) => js_literal(s).into_owned(),
        Expression::TemplateLiteral(t) => normalize_template(t),
        _ => return None,
    };
    (!path.starts_with("//")).then_some(path)
}
