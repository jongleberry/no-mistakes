use crate::ast::js_literal;
use oxc_ast::ast::{
    Expression, ObjectExpression, ObjectMethodProperty, ObjectPropertyKind, PropertyKey,
};

pub fn property_expression<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
) -> Option<&'a Expression<'a>> {
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            continue;
        };
        if property.key.is_computed() {
            continue;
        }
        if property_key_name(&property.key).as_deref() == Some(name) {
            return Some(&property.value);
        }
    }
    None
}

pub fn method_property<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
) -> Option<&'a ObjectMethodProperty<'a>> {
    let mut found = None;
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                if !property.key.is_computed()
                    && property_key_name(&property.key).as_deref() == Some(name)
                {
                    found = None;
                }
            }
            ObjectPropertyKind::MethodProperty(property) => {
                if !property.key.is_computed()
                    && property_key_name(&property.key).as_deref() == Some(name)
                {
                    found = Some(&**property);
                }
            }
            ObjectPropertyKind::SpreadProperty(_) => {}
        }
    }
    found
}

fn property_key_name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(identifier) => Some(identifier.name.to_string()),
        PropertyKey::StaticStringLiteral(literal) => Some(js_literal(literal).into_owned()),
        _ => None,
    }
}

// An empty list inherits root options. Keep unknown entries so partial callers
// can retain literal siblings without treating an unknown list as absent.
pub fn project_objects<'a>(
    root: &'a ObjectExpression<'a>,
) -> Vec<Option<&'a ObjectExpression<'a>>> {
    if method_property(root, "projects").is_some() {
        return vec![None];
    }
    let Some(value) = property_expression(root, "projects") else {
        return Vec::new();
    };
    let Expression::ArrayExpression(projects) = value.get_inner_expression() else {
        return vec![None];
    };
    projects.elements.iter().map(array_element_object).collect()
}

fn array_element_object<'a>(
    element: &'a oxc_ast::ast::ArrayExpressionElement<'a>,
) -> Option<&'a ObjectExpression<'a>> {
    match element {
        oxc_ast::ast::ArrayExpressionElement::ObjectExpression(object) => Some(object),
        _ => None,
    }
}
