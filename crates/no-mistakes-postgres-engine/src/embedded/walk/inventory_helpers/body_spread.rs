//! Options objects whose properties are all known, and spreads of them.

use super::body::{BodyWalker, ScopeBinding, TrackedBinding};
use super::body_alias::resolve_tracked_expr;
use super::model::ExecutorOrigin;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Expression, LogicalOperator, ObjectExpression, ObjectPropertyKind, PropertyKey,
};
use oxc_ast_visit::Visit;

/// Each property of an options object, with the executor it holds, if any.
pub(super) type Fields = Vec<(String, Option<TrackedBinding>)>;

/// What the rest of an object literal does to a property set before it. The
/// strongest effect wins: a replaced property is gone, whatever else follows.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Later {
    Keeps,
    /// A spread or a computed key that may replace the property.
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

    /// The properties of an object literal, `None` when one cannot be read.
    pub(super) fn object_fields(&self, object: &ObjectExpression<'a>) -> Option<Fields> {
        let mut fields = Fields::new();
        for property in &object.properties {
            let added = match property {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    self.known_fields(&spread.argument)?.clone()
                }
                ObjectPropertyKind::ObjectProperty(p) => {
                    vec![(static_name(&p.key)?, self.field_value(&p.value)?)]
                }
                ObjectPropertyKind::MethodProperty(_) => return None,
            };
            fields.retain(|(key, _)| added.iter().all(|(new, _)| new != key));
            fields.extend(added);
        }
        Some(fields)
    }

    fn field_value(&self, value: &Expression<'a>) -> Option<Option<TrackedBinding>> {
        if let Some(binding) = resolve_tracked_expr(self, value) {
            return Some(Some(binding));
        }
        match unwrap_ts_wrappers(value) {
            // An executor one level further down is not tracked.
            Expression::Identifier(_) => self
                .known_fields(value)
                .is_none_or(|nested| nested.iter().all(|(_, held)| held.is_none()))
                .then_some(None),
            Expression::StringLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::BooleanLiteral(_) => Some(None),
            _ => None,
        }
    }

    /// What `properties` do to a `key` that was set before them.
    pub(super) fn later(&self, properties: &[ObjectPropertyKind<'a>], key: &str) -> Later {
        let effect = |property: &ObjectPropertyKind<'a>| {
            let name = match property {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    return self.spread_sets(&spread.argument, key);
                }
                ObjectPropertyKind::ObjectProperty(p) => static_name(&p.key),
                ObjectPropertyKind::MethodProperty(p) => static_name(&p.key),
            };
            match name {
                Some(name) if name == key => Later::Replaces,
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
                Some(fields) if fields.iter().any(|(name, _)| name == key) => Later::Replaces,
                Some(_) => Later::Keeps,
                None => Later::Unread,
            },
        }
    }

    /// `origin` without the properties that `properties` replace after a spread.
    pub(super) fn without_replaced(
        &self,
        origin: ExecutorOrigin,
        properties: &[ObjectPropertyKind<'a>],
    ) -> ExecutorOrigin {
        let (index, mut keys) = match origin {
            ExecutorOrigin::Param(index) => (index, Vec::new()),
            ExecutorOrigin::Rest(index, keys) => (index, keys),
            other => return other,
        };
        keys.extend(properties.iter().filter_map(|property| match property {
            ObjectPropertyKind::ObjectProperty(p) => static_name(&p.key),
            _ => None,
        }));
        if keys.is_empty() {
            ExecutorOrigin::Param(index)
        } else {
            ExecutorOrigin::Rest(index, keys)
        }
    }

    /// The executor in `{ query: tx }`, an object that runs SQL through `.query`
    /// just as the executor itself does.
    pub(super) fn query_holder(&self, value: &Expression<'a>) -> Option<TrackedBinding> {
        let inline;
        let fields = match unwrap_ts_wrappers(value) {
            Expression::ObjectExpression(object) => {
                inline = self.object_fields(object)?;
                &inline
            }
            value => self.known_fields(value)?,
        };
        let mut held = fields
            .iter()
            .filter_map(|(key, binding)| Some((key, binding.as_ref()?)));
        match (held.next(), held.next()) {
            (Some((key, binding)), None) if key == "query" => Some(binding.clone()),
            _ => None,
        }
    }

    /// Visit what an inline options object holds beside its executor.
    pub(super) fn visit_other_fields(&mut self, value: &Expression<'a>) {
        let Expression::ObjectExpression(object) = unwrap_ts_wrappers(value) else {
            return;
        };
        for property in &object.properties {
            if let ObjectPropertyKind::ObjectProperty(p) = property {
                if resolve_tracked_expr(self, &p.value).is_none() {
                    self.visit_expression(&p.value);
                }
            }
        }
    }
}
