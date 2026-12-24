//! Whether a call passes text that can be SQL.

use crate::fx::FxHashSet;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, CallExpression, Expression, ObjectPropertyKind};

/// A library function is trusted with its own SQL, not with SQL its caller
/// writes. A name such as a savepoint label has no whitespace; a statement has.
pub(super) fn passes_sql_text(call: &CallExpression<'_>, constants: &FxHashSet<String>) -> bool {
    call.arguments
        .iter()
        .filter_map(|argument| argument.as_expression())
        .any(|argument| can_be_sql(argument, constants))
}

pub(super) fn can_be_sql(expr: &Expression<'_>, constants: &FxHashSet<String>) -> bool {
    let can = |expr: &Expression<'_>| can_be_sql(expr, constants);
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(text) => text.value.as_str().is_none_or(has_space),
        Expression::TemplateLiteral(template) => template
            .quasis
            .iter()
            .any(|quasi| has_space(&quasi.value.raw)),
        Expression::TaggedTemplateExpression(_) => true,
        Expression::BinaryExpression(sum) if sum.operator == BinaryOperator::Addition => {
            can(&sum.left) || can(&sum.right)
        }
        Expression::ConditionalExpression(choice) => {
            can(&choice.consequent) || can(&choice.alternate)
        }
        Expression::LogicalExpression(choice) => can(&choice.left) || can(&choice.right),
        Expression::ObjectExpression(object) => object.properties.iter().any(
            |property| matches!(property, ObjectPropertyKind::ObjectProperty(p) if can(&p.value)),
        ),
        Expression::ArrayExpression(array) => array
            .elements
            .iter()
            .filter_map(|element| element.as_expression())
            .any(can),
        Expression::Identifier(id) => constants.contains(id.name.as_str()),
        _ => false,
    }
}

fn has_space(text: &str) -> bool {
    text.trim().contains(char::is_whitespace)
}
