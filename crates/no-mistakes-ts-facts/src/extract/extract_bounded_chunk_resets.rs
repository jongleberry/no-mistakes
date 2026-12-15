fn scalar_overwrite(expression: &Expression<'_>) -> bool {
    let expression = crate::syntax_helpers::unwrap_ts_wrappers(expression);
    (expression.is_literal() && !matches!(expression, Expression::RegExpLiteral(_)))
        || expression.is_no_substitution_template()
        || matches!(expression, Expression::UnaryExpression(unary)
            if unary.operator == oxc_ast::ast::UnaryOperator::UnaryNegation
                && matches!(unary.argument.get_inner_expression(),
                    Expression::NumericLiteral(_) | Expression::BigIntLiteral(_)))
}

fn literal_record(expression: &Expression<'_>) -> bool {
    matches!(expression.get_inner_expression(), Expression::ObjectExpression(object)
        if object.properties.iter().all(|property| matches!(property,
            oxc_ast::ast::ObjectPropertyKind::ObjectProperty(field)
                if !field.key.is_computed() && scalar_overwrite(&field.value))))
}
