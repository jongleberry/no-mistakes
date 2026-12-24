//! Whether text put together from parts can be SQL.

use super::sql_summary::SqlSummary;
use super::sql_text::summarize;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, Expression};

/// Text put together from parts: a template or a sum.
pub(super) fn concatenation<'b, 'a>(expr: &'b Expression<'a>, out: &mut SqlSummary) {
    let mut parts = Vec::new();
    flatten(expr, &mut parts);
    let spaced = |text: &Option<&str>| text.is_none_or(|t| t.contains(char::is_whitespace));
    if parts
        .iter()
        .any(|part| matches!(part, Part::Text(t) if spaced(t)))
    {
        out.possible = true;
        return;
    }
    // Text in front names what follows, as in `sp_${id}`.
    let first = parts
        .iter()
        .find(|part| !matches!(part, Part::Text(Some(""))));
    if matches!(first, Some(Part::Text(_))) {
        return;
    }
    for part in parts {
        if let Part::Value(value) = part {
            summarize(value, out);
        }
    }
}

enum Part<'b, 'a> {
    Text(Option<&'b str>),
    Value(&'b Expression<'a>),
}

fn flatten<'b, 'a>(expr: &'b Expression<'a>, parts: &mut Vec<Part<'b, 'a>>) {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(text) => parts.push(Part::Text(text.value.as_str())),
        Expression::TemplateLiteral(template) => {
            for (index, quasi) in template.quasis.iter().enumerate() {
                let cooked = quasi.value.cooked.as_ref();
                parts.push(Part::Text(cooked.and_then(|text| text.as_str().into())));
                if let Some(value) = template.expressions.get(index) {
                    flatten(value, parts);
                }
            }
        }
        Expression::BinaryExpression(sum) if sum.operator == BinaryOperator::Addition => {
            flatten(&sum.left, parts);
            flatten(&sum.right, parts);
        }
        value => parts.push(Part::Value(value)),
    }
}
