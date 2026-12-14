use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectExpression, ObjectPropertyKind};

pub(super) fn array_element_object<'a>(
    element: &'a ArrayExpressionElement<'a>,
) -> Option<&'a ObjectExpression<'a>> {
    match element {
        ArrayExpressionElement::ObjectExpression(object) => Some(object),
        _ => None,
    }
}

pub(super) fn element_identifier_name<'a>(
    element: &'a ArrayExpressionElement<'a>,
) -> Option<&'a str> {
    let expr = match element {
        ArrayExpressionElement::SpreadElement(s) => s.argument.get_inner_expression(),
        _ => element.as_expression()?.get_inner_expression(),
    };
    match expr {
        Expression::Identifier(id) => Some(id.name.as_str()),
        _ => None,
    }
}

pub fn may_override_selection(root: &ObjectExpression<'_>) -> bool {
    root.properties.iter().any(|property| match property {
        ObjectPropertyKind::SpreadProperty(_) => true,
        ObjectPropertyKind::ObjectProperty(p) => p.key.is_computed(),
        ObjectPropertyKind::MethodProperty(p) => p.key.is_computed(),
    })
}
