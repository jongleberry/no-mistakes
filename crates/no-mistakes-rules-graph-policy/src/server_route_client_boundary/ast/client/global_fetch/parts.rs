use oxc_ast::ast::{BinaryOperator, Expression};
use oxc_syntax::reference::ReferenceId;

pub(super) enum UrlPart {
    Static(String),
    Ref(ReferenceId),
    Dynamic,
}

pub(super) fn collect_expr_parts(expr: &Expression<'_>, out: &mut Vec<UrlPart>) {
    if matches!(out.last(), Some(UrlPart::Dynamic)) {
        return;
    }
    match expr.get_inner_expression() {
        Expression::StringLiteral(lit) => {
            push_static(no_mistakes_core::ast::js_literal(lit).into_owned(), out);
        }
        Expression::TemplateLiteral(template) => {
            for (index, quasi) in template.quasis.iter().enumerate() {
                push_static(
                    no_mistakes_core::ast::template_quasi_text(quasi).into_owned(),
                    out,
                );
                if let Some(sub) = template.expressions.get(index) {
                    collect_expr_parts(sub, out);
                    if matches!(out.last(), Some(UrlPart::Dynamic)) {
                        return;
                    }
                }
            }
        }
        Expression::BinaryExpression(bin) if bin.operator == BinaryOperator::Addition => {
            collect_expr_parts(&bin.left, out);
            collect_expr_parts(&bin.right, out);
        }
        Expression::Identifier(id) => {
            out.push(id.reference_id.get().map_or(UrlPart::Dynamic, UrlPart::Ref));
        }
        _ => out.push(UrlPart::Dynamic),
    }
}

fn push_static(text: String, out: &mut Vec<UrlPart>) {
    if !text.is_empty() {
        out.push(UrlPart::Static(text));
    }
}

pub(super) fn has_http_scheme_prefix(text: &str) -> bool {
    text.get(..7)
        .is_some_and(|p| p.eq_ignore_ascii_case("http://"))
        || text
            .get(..8)
            .is_some_and(|p| p.eq_ignore_ascii_case("https://"))
}
