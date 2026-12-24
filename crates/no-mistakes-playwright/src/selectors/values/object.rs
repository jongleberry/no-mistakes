use super::{Access, Resolver};
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectProperty, ObjectPropertyKind};

impl<'a> Resolver<'_, 'a> {
    pub(super) fn object(&mut self, expression: &Expression<'a>, access: &Access) -> Vec<String> {
        let Expression::ObjectExpression(object) = expression else {
            return Vec::new();
        };
        match access {
            Access::Member(key) => {
                let value = certain_members(object, |property| &property.value).remove(key);
                value.map_or_else(Vec::new, |value| self.expression(value, &Access::Value))
            }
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

/// What `read` gives for each key that has a value for certain: a later spread
/// or computed key may replace any earlier one. One pass over the properties.
pub(super) fn certain_members<'e, 'a, T>(
    object: &'e ObjectExpression<'a>,
    mut read: impl FnMut(&'e ObjectProperty<'a>) -> T,
) -> FxHashMap<String, T> {
    let mut members = FxHashMap::default();
    for property in &object.properties {
        let (key, value) = match property {
            ObjectPropertyKind::ObjectProperty(property) => (&property.key, Some(read(property))),
            // A method or accessor has no string to give.
            ObjectPropertyKind::MethodProperty(method) => (&method.key, None),
            ObjectPropertyKind::SpreadProperty(_) => {
                members.clear();
                continue;
            }
        };
        let Some(name) = key.static_name() else {
            members.clear();
            continue;
        };
        let Some(name) = name.as_str() else {
            continue;
        };
        match value {
            Some(value) => members.insert(name.to_string(), value),
            None => members.remove(name),
        };
    }
    members
}
