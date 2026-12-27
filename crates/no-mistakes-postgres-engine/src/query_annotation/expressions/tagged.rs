use super::{expression, Expr};
use crate::embedded::render_hole;
use oxc_ast::ast::{Expression, TaggedTemplateExpression, TemplateLiteral};

pub(super) fn template(value: &TemplateLiteral<'_>, source: &str) -> Expr {
    let mut parts = Vec::new();
    for (index, quasi) in value.quasis.iter().enumerate() {
        if index > 0 {
            parts.push(expression(&value.expressions[index - 1], source));
        }
        quasi
            .value
            .cooked
            .as_ref()
            .expect("successful untagged templates have cooked text");
        parts.push(Expr::Text(
            no_mistakes_ts_facts::ast::template_quasi_text(quasi).into_owned(),
        ));
    }
    Expr::Template(parts)
}

pub(super) fn tagged(
    value: &TaggedTemplateExpression<'_>,
    _expr: &Expression<'_>,
    source: &str,
) -> Expr {
    let tag = crate::embedded::tags::static_tag(&value.tag)
        .map(|(_, path)| path)
        .unwrap_or_default();
    let parts = if tag == "String.raw" {
        let mut parts = Vec::new();
        for (index, quasi) in value.quasi.quasis.iter().enumerate() {
            if index > 0 {
                parts.push(expression(&value.quasi.expressions[index - 1], source));
            }
            parts.push(Expr::Text(quasi.value.raw.to_string()));
        }
        parts
    } else {
        let mut parts = Vec::new();
        for (index, quasi) in value.quasi.quasis.iter().enumerate() {
            if index > 0 {
                let previous =
                    no_mistakes_ts_facts::ast::template_quasi_text(&value.quasi.quasis[index - 1]);
                let rendered = render_hole(
                    &previous,
                    &value.quasi.expressions[index - 1],
                    index,
                    "",
                    false,
                );
                parts.push(Expr::Text(rendered.text));
            }
            parts.push(Expr::Text(
                no_mistakes_ts_facts::ast::template_quasi_text(quasi).into_owned(),
            ));
        }
        parts
    };
    let mut effects = vec![expression(&value.tag, source)];
    if tag != "String.raw" {
        effects.extend(
            value
                .quasi
                .expressions
                .iter()
                .map(|expr| expression(expr, source)),
        );
    }
    Expr::Tagged(tag, parts, effects)
}
