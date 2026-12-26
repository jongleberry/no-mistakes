use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};

/// Only reject simple, self-contained stubs. Spreads, references and
/// executable bodies can forward a registration to the real runner.
pub(super) fn is_stub(object: &ObjectExpression<'_>) -> bool {
    object.properties.iter().all(|property| {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return false;
        };
        match unwrap_ts_wrappers(&property.value) {
            Expression::ArrowFunctionExpression(arrow) => {
                arrow
                    .get_function_body()
                    .is_some_and(|body| body.statements.is_empty())
                    || arrow.get_expression().is_some_and(|body| {
                        matches!(unwrap_ts_wrappers(body), Expression::Identifier(_))
                    })
            }
            Expression::FunctionExpression(function) => function
                .body
                .as_ref()
                .is_some_and(|body| body.statements.is_empty()),
            _ => false,
        }
    })
}
