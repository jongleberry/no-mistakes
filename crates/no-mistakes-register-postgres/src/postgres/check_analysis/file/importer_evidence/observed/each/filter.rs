//! The filter may select any subset. Only its access to the rows matters.
use oxc_ast::ast::{Argument, BinaryOperator, BindingPattern, Expression, UnaryOperator};
use oxc_semantic::{Semantic, SymbolId};

pub(super) fn reads_field(semantic: &Semantic<'_>, args: &[Argument<'_>]) -> bool {
    let [Argument::ArrowFunctionExpression(predicate)] = args else {
        return false;
    };
    let [param] = predicate.params.items.as_slice() else {
        return false;
    };
    if predicate.r#async || predicate.params.rest.is_some() || param.initializer.is_some() {
        return false;
    }
    let Some(body) = predicate.body.as_expression() else {
        return false;
    };
    match &param.pattern {
        BindingPattern::BindingIdentifier(row) => {
            let Some(Expression::StaticMemberExpression(field)) = compared(body) else {
                return false;
            };
            !field.optional && bound(semantic, &field.object, row.symbol_id.get())
        }
        BindingPattern::ObjectPattern(fields) => {
            let [field] = fields.properties.as_slice() else {
                return false;
            };
            let BindingPattern::BindingIdentifier(value) = &field.value else {
                return false;
            };
            fields.rest.is_none()
                && !field.key.is_computed()
                && compared(body)
                    .or_else(|| membership(body))
                    .is_some_and(|arg| bound(semantic, arg, value.symbol_id.get()))
        }
        _ => false,
    }
}

fn bound(semantic: &Semantic<'_>, expr: &Expression<'_>, symbol: Option<SymbolId>) -> bool {
    matches!(expr, Expression::Identifier(id) if symbol.is_some()
        && semantic.scoping().get_reference(id.reference_id()).symbol_id() == symbol)
}

fn compared<'a>(body: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    let Expression::BinaryExpression(test) = body else {
        return None;
    };
    (matches!(test.right, Expression::StringLiteral(_))
        && matches!(
            test.operator,
            BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
        ))
    .then_some(&test.left)
}

// No assumption about the receiver or result: only the destructured field
// can reach the method, never the row or the array supplied to the filter.
fn membership<'a>(body: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    let body = match body {
        Expression::UnaryExpression(test) if test.operator == UnaryOperator::LogicalNot => {
            &test.argument
        }
        other => other,
    };
    let Expression::CallExpression(call) = body else {
        return None;
    };
    let Expression::StaticMemberExpression(method) = &call.callee else {
        return None;
    };
    let [argument] = call.arguments.as_slice() else {
        return None;
    };
    if call.optional
        || method.optional
        || method.property.name != "includes"
        || !matches!(method.object, Expression::Identifier(_))
    {
        return None;
    }
    argument.as_expression()
}
