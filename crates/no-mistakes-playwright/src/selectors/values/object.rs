use super::{Access, Resolver};
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};

impl<'a> Resolver<'_, 'a> {
    pub(super) fn object(&mut self, expression: &Expression<'a>, access: &Access) -> Vec<String> {
        let Expression::ObjectExpression(object) = expression else {
            return Vec::new();
        };
        match access {
            Access::Member(key) => match property(object, key) {
                Some(value) => self.expression(value, &Access::Value),
                None => Vec::new(),
            },
            _ => object
                .properties
                .iter()
                .filter_map(|property| match property {
                    ObjectPropertyKind::ObjectProperty(property) if !property.key.is_computed() => {
                        Some(&property.value)
                    }
                    _ => None,
                })
                .flat_map(|value| self.expression(value, &Access::Value))
                .collect(),
        }
    }
}

/// The value `key` has for certain: a later spread or computed key may replace it.
fn property<'e, 'a>(object: &'e ObjectExpression<'a>, key: &str) -> Option<&'e Expression<'a>> {
    let mut found = None;
    for property in &object.properties {
        let (key_node, value) = match property {
            ObjectPropertyKind::ObjectProperty(property) => (&property.key, Some(&property.value)),
            // A method or accessor has no string to give.
            ObjectPropertyKind::MethodProperty(method) => (&method.key, None),
            ObjectPropertyKind::SpreadProperty(_) => {
                found = None;
                continue;
            }
        };
        if key_node.is_specific_static_name(key) {
            found = value;
        } else if key_node.static_name().is_none() {
            found = None;
        }
    }
    found
}
