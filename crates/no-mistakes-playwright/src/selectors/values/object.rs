use super::origin::{at_most, one_of_members};
use super::{Access, Resolver, StaticValue};
use crate::facts::static_exports::hidden_member;
use no_mistakes_ts_analysis::playwright_selectors::Certainty;
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{Expression, ObjectExpression, ObjectProperty, ObjectPropertyKind, PropertyKey};

impl<'a> Resolver<'_, 'a> {
    pub(super) fn object(
        &mut self,
        expression: &Expression<'a>,
        access: &Access,
    ) -> Vec<StaticValue> {
        let Expression::ObjectExpression(object) = expression else {
            return self.unread();
        };
        let (Access::Member(key) | Access::Key(key)) = access else {
            return self.any_member(object, &FxHashSet::default());
        };
        let (mut members, has_accessor) = named_members(object, |property| &property.value);
        if matches!(access, Access::Key(_)) && (has_accessor || !members.contains_key(key)) {
            let mut any = self.any_member(object, &FxHashSet::default());
            hidden_member(&mut any, &self.file.place(object.span.start), key);
            self.gap = true;
            return any;
        }
        let Some(value) = members.remove(key) else {
            return self.unread();
        };
        let mut values = self.expression(value, &Access::Value);
        if has_accessor {
            self.gap = true;
            at_most(&mut values, Certainty::Partial);
        }
        values
    }

    /// The strings of every member. One `written` to later may be gone.
    pub(super) fn any_member(
        &mut self,
        object: &ObjectExpression<'a>,
        written: &FxHashSet<String>,
    ) -> Vec<StaticValue> {
        let mut values = Vec::new();
        for property in &object.properties {
            match property {
                ObjectPropertyKind::ObjectProperty(property) if !property.key.is_computed() => {
                    let mut found = self.expression(&property.value, &Access::Value);
                    if is_written(&property.key, written) {
                        self.gap = true;
                        at_most(&mut found, Certainty::Partial);
                    }
                    values.extend(found);
                }
                _ => self.gap = true,
            }
        }
        if object.properties.len() > 1 {
            one_of_members(&mut values, self.file.place(object.span.start));
        }
        values
    }
}

pub(super) fn is_written(key: &PropertyKey<'_>, written: &FxHashSet<String>) -> bool {
    key.static_name()
        .and_then(|name| name.as_str().map(|name| written.contains(name)))
        .unwrap_or(false)
}

/// Keep named candidates separate from their certainty. A later spread
/// or computed key may replace any earlier one. One pass over the properties.
pub(super) fn named_members<'e, 'a, T>(
    object: &'e ObjectExpression<'a>,
    mut read: impl FnMut(&'e ObjectProperty<'a>) -> T,
) -> (FxHashMap<String, T>, bool) {
    let mut members = FxHashMap::default();
    let mut has_accessor = false;
    for property in &object.properties {
        let (key, value) = match property {
            ObjectPropertyKind::ObjectProperty(property) => (&property.key, Some(read(property))),
            // Reading an accessor can change any sibling through its receiver.
            // Such reads have no explicit call or write on the map binding.
            ObjectPropertyKind::MethodProperty(method) => {
                has_accessor |= method.kind != oxc_ast::ast::ObjectMethodKind::Method;
                (&method.key, None)
            }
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
    (members, has_accessor)
}
