//! Options objects whose properties are all known, and spreads of them.

use super::body::{BodyWalker, ScopeBinding};
use super::body_proof::Held;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Expression, LogicalOperator, ObjectExpression, ObjectPropertyKind, PropertyKey,
};

/// Each property of an options object, with what it holds.
pub(super) type Fields = Vec<(String, Held)>;

/// What the rest of an object literal does to a property set before it. The
/// strongest effect wins: a replaced property is gone, whatever else follows.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Later {
    Keeps,
    /// A spread, a computed key or a value that may replace the executor. It may
    /// also bring back the same one.
    Unread,
    Replaces,
}

impl Later {
    /// Only one of the two runs. A property that one of them keeps can arrive.
    fn either(self, other: Self) -> Self {
        if self == other {
            self
        } else if self == Self::Unread || other == Self::Unread {
            Self::Unread
        } else {
            Self::Keeps
        }
    }
}

pub(super) fn static_name(key: &PropertyKey<'_>) -> Option<String> {
    let name = key.static_name().filter(|_| !key.is_computed())?;
    name.as_str().map(str::to_owned)
}

impl<'a> BodyWalker<'a, '_> {
    /// The properties of the object that `value` names, when all are known.
    pub(super) fn known_fields(&self, value: &Expression<'a>) -> Option<&Fields> {
        let Expression::Identifier(id) = unwrap_ts_wrappers(value) else {
            return None;
        };
        match self.lookup_binding(id.name.as_str()) {
            Some(ScopeBinding::Options(fields)) => Some(fields),
            _ => None,
        }
    }

    /// The properties of an object literal, `None` when one cannot be read or when
    /// an unread value takes the place of an executor.
    pub(super) fn object_fields(&self, object: &ObjectExpression<'a>) -> Option<Fields> {
        let mut fields = Fields::new();
        for property in &object.properties {
            let added = match property {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    if let Some(known) = self.known_fields(&spread.argument) {
                        known.clone()
                    } else {
                        let names = self.module_object(&spread.argument)?;
                        names
                            .iter()
                            .map(|name| (name.clone(), Held::Unread))
                            .collect()
                    }
                }
                ObjectPropertyKind::ObjectProperty(p) => {
                    vec![(static_name(&p.key)?, self.field_value(&p.value)?)]
                }
                ObjectPropertyKind::MethodProperty(_) => return None,
            };
            for (key, held) in &added {
                let executor =
                    |(name, old): &(String, Held)| name == key && old.executor().is_some();
                if matches!(held, Held::Unread) && fields.iter().any(executor) {
                    return None;
                }
            }
            fields.retain(|(key, _)| added.iter().all(|(new, _)| new != key));
            fields.extend(added);
        }
        Some(fields)
    }

    fn field_value(&self, value: &Expression<'a>) -> Option<Held> {
        let held = self.held(value);
        // An executor one level further down is not tracked.
        let readable = !matches!(held, Held::Unread)
            || matches!(unwrap_ts_wrappers(value), Expression::Identifier(_))
                && self.known_fields(value).is_none_or(|nested| {
                    nested.iter().all(|(_, inner)| inner.executor().is_none())
                });
        readable.then_some(held)
    }

    /// What `properties` do to a `key` that was set before them.
    pub(super) fn later(&self, properties: &[ObjectPropertyKind<'a>], key: &str) -> Later {
        let effect = |property: &ObjectPropertyKind<'a>| {
            let (name, held) = match property {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    return self.spread_sets(&spread.argument, key);
                }
                ObjectPropertyKind::ObjectProperty(p) => (static_name(&p.key), self.held(&p.value)),
                ObjectPropertyKind::MethodProperty(p) => (static_name(&p.key), Held::Unread),
            };
            match name {
                Some(name) if name == key => self.replaces(&held),
                Some(_) => Later::Keeps,
                None => Later::Unread,
            }
        };
        properties.iter().map(effect).max().unwrap_or(Later::Keeps)
    }

    fn spread_sets(&self, value: &Expression<'a>, key: &str) -> Later {
        match unwrap_ts_wrappers(value) {
            Expression::ObjectExpression(object) => self.later(&object.properties, key),
            Expression::ConditionalExpression(choice) => self
                .spread_sets(&choice.consequent, key)
                .either(self.spread_sets(&choice.alternate, key)),
            Expression::LogicalExpression(logical) if logical.operator == LogicalOperator::And => {
                Later::Keeps.either(self.spread_sets(&logical.right, key))
            }
            value => match self.known_fields(value) {
                Some(fields) => fields
                    .iter()
                    .find(|(name, _)| name == key)
                    .map_or(Later::Keeps, |(_, held)| self.replaces(held)),
                None => match self.module_object(value) {
                    Some(names) if !names.contains(key) => Later::Keeps,
                    _ => Later::Unread,
                },
            },
        }
    }
}
