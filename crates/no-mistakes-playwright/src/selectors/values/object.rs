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
        match access {
            Access::Member(key) => {
                match certain_members(object, |property| &property.value).remove(key) {
                    Some(value) => self.expression(value, &Access::Value),
                    None => self.unread(),
                }
            }
            Access::Key(key) => {
                match certain_members(object, |property| &property.value).remove(key) {
                    Some(value) => self.expression(value, &Access::Value),
                    None => {
                        let mut any = self.any_member(object, &FxHashSet::default());
                        hidden_member(&mut any, &self.file.place(object.span.start), key);
                        self.gap = true;
                        any
                    }
                }
            }
            _ => self.any_member(object, &FxHashSet::default()),
        }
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

/// What `read` gives for each key that has a value for certain: a later spread
/// or computed key may replace any earlier one. One pass over the properties.
pub(super) fn certain_members<'e, 'a, T>(
    object: &'e ObjectExpression<'a>,
    mut read: impl FnMut(&'e ObjectProperty<'a>) -> T,
) -> FxHashMap<String, T> {
    let mut members = FxHashMap::default();
    let mut has_accessor = false;
    for property in &object.properties {
        let (key, value) = match property {
            ObjectPropertyKind::ObjectProperty(property) => (&property.key, Some(read(property))),
            // Reading an accessor can change any sibling through its receiver.
            // Such reads have no explicit call or write on the map binding.
            ObjectPropertyKind::MethodProperty(method)
                if method.kind != oxc_ast::ast::ObjectMethodKind::Method =>
            {
                has_accessor = true;
                continue;
            }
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
    // The caller still needs every literal value for dynamic member reads.
    if has_accessor {
        members.clear();
    }
    members
}
