use super::{PathOrigin, Projector};
use crate::fx::FxHashMap;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectMethodKind, ObjectPropertyKind};

impl<'a> Projector<'a, '_> {
    pub(super) fn object_member_origin(
        &mut self,
        expression: &Expression<'a>,
        object: &ObjectExpression<'a>,
        key: &str,
        depth: usize,
    ) -> Option<PathOrigin> {
        let mut final_accessors = FxHashMap::default();
        for property in &object.properties {
            let (key, accessor) = match property {
                ObjectPropertyKind::ObjectProperty(property) => (&property.key, false),
                ObjectPropertyKind::MethodProperty(property) => {
                    (&property.key, property.kind != ObjectMethodKind::Method)
                }
                ObjectPropertyKind::SpreadProperty(_) => continue,
            };
            if !key.is_computed() {
                if let Some(name) = crate::ast::property_key_name(key) {
                    let proto_data = matches!(property, ObjectPropertyKind::ObjectProperty(_))
                        && name == "__proto__";
                    if !proto_data {
                        final_accessors.insert(name.into_owned(), accessor);
                    }
                }
            }
        }
        if final_accessors.values().any(|accessor| *accessor) {
            return None;
        }
        if object
            .properties
            .iter()
            .any(|property| matches!(property, ObjectPropertyKind::SpreadProperty(_)))
        {
            return self.object_shape(expression, depth + 1).0.remove(key);
        }
        let mut value = None;
        for property in &object.properties {
            let (property_key, data_value) = match property {
                ObjectPropertyKind::ObjectProperty(property) => {
                    (&property.key, Some(&property.value))
                }
                ObjectPropertyKind::MethodProperty(property) => (&property.key, None),
                ObjectPropertyKind::SpreadProperty(_) => continue,
            };
            if property_key.is_computed() {
                return None;
            }
            if crate::ast::property_key_name(property_key).as_deref() == Some(key) {
                value = Some(data_value);
            }
        }
        value.map(|value| {
            value.map_or_else(PathOrigin::unknown, |value| self.origin(value, depth + 1))
        })
    }
}
