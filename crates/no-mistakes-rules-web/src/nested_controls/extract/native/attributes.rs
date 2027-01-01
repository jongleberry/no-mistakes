use oxc_ast::ast::{
    JSXAttribute, JSXAttributeItem, JSXAttributeName, JSXAttributeValue, JSXExpression,
    JSXOpeningElement, UnaryOperator,
};

pub(super) enum Attr<'a> {
    None,
    Text(&'a str),
    Yes,
    No,
    Number,
    Dynamic,
}

fn literal<'a>(attr: &'a JSXAttribute<'_>) -> Attr<'a> {
    match &attr.value {
        None => Attr::Yes,
        Some(JSXAttributeValue::StringLiteral(s)) => {
            s.value.as_str().map_or(Attr::Dynamic, Attr::Text)
        }
        Some(JSXAttributeValue::ExpressionContainer(container)) => match &container.expression {
            JSXExpression::StringLiteral(s) => s.value.as_str().map_or(Attr::Dynamic, Attr::Text),
            JSXExpression::BooleanLiteral(b) => {
                if b.value {
                    Attr::Yes
                } else {
                    Attr::No
                }
            }
            JSXExpression::NullLiteral(_) => Attr::None,
            JSXExpression::NumericLiteral(_) => Attr::Number,
            JSXExpression::UnaryExpression(u) if u.operator == UnaryOperator::UnaryNegation => {
                Attr::Number
            }
            _ => Attr::Dynamic,
        },
        _ => Attr::Dynamic,
    }
}

pub(super) fn attribute<'a>(opening: &'a JSXOpeningElement<'_>, key: &str) -> Attr<'a> {
    for item in opening.attributes.iter().rev() {
        match item {
            JSXAttributeItem::SpreadAttribute(_) => return Attr::Dynamic,
            JSXAttributeItem::Attribute(attr) if matches!(&attr.name, JSXAttributeName::Identifier(id) if id.name.eq_ignore_ascii_case(key)) =>
            {
                return literal(attr);
            }
            _ => {}
        }
    }
    Attr::None
}
