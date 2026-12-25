//! Options objects whose properties are all known, and spreads of them.

use super::body::BodyWalker;
use super::body_alias::resolve_tracked_expr;
use super::body_proof::Held;
use super::library_built::built;
use super::model::ExecutorOrigin;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Expression, LogicalOperator, ObjectExpression, ObjectPropertyKind, PropertyKey,
};
use oxc_span::GetSpan;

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
        built(self, value).map(|built| &built.fields)
    }

    /// Whether the object that `value` names may have changed before this use.
    fn changed(&self, value: &Expression<'a>) -> bool {
        let at = unwrap_ts_wrappers(value).span().start;
        built(self, value)
            .is_some_and(|built| !self.ctx.object_changes.settled_at(built.declared, at))
    }

    /// What a spread of `value` sets. A property of an object that may have changed
    /// before the spread no longer proves that another executor is in it.
    pub(super) fn spread_fields(&self, value: &Expression<'a>) -> Option<Fields> {
        let built = built(self, value)?;
        let changed = self.changed(value);
        let fields = built.fields.iter().cloned().map(|(key, held)| match held {
            Held::Another if changed => (key, Held::Unread),
            Held::Executor(held) => (key, Held::Executor(held.passed_by(value))),
            Held::Holder(held) => (key, Held::Holder(held.passed_by(value))),
            held => (key, held),
        });
        Some(fields.collect())
    }

    /// The properties of an object literal, `None` when one cannot be read or when
    /// an unread value takes the place of an executor. So does any other value in an
    /// object that is not `settled`, as it may hold the executor again later.
    pub(super) fn object_fields(
        &self,
        object: &ObjectExpression<'a>,
        settled: bool,
    ) -> Option<Fields> {
        let mut fields = Fields::new();
        // An object with a spread is a copy, also when it writes the executor itself.
        let copy = object
            .properties
            .iter()
            .any(|property| matches!(property, ObjectPropertyKind::SpreadProperty(_)));
        for property in &object.properties {
            let added = match property {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    if let Some(known) = self.spread_fields(&spread.argument) {
                        known
                    } else {
                        let names = self.module_object(&spread.argument)?;
                        names
                            .iter()
                            .map(|name| (name.clone(), Held::Unread))
                            .collect()
                    }
                }
                ObjectPropertyKind::ObjectProperty(p) => {
                    let held = match self.field_value(&p.value)? {
                        Held::Executor(own) if copy => Held::Executor(own.passed_by(&p.value)),
                        held => held,
                    };
                    vec![(static_name(&p.key)?, held)]
                }
                ObjectPropertyKind::MethodProperty(_) => return None,
            };
            for (key, held) in &added {
                let executor =
                    |(name, old): &(String, Held)| name == key && old.any_executor().is_some();
                let unread = match (held, property) {
                    (Held::Holder(_) | Held::Unread, _) => true,
                    (Held::Another, _) => !settled,
                    // Another transaction, in an object that may hold this one by now.
                    (Held::Executor(_), ObjectPropertyKind::SpreadProperty(spread)) => {
                        self.changed(&spread.argument)
                    }
                    (Held::Executor(_), _) => false,
                };
                if unread && fields.iter().any(executor) {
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
        if !matches!(held, Held::Unread) {
            return Some(held);
        }
        if !matches!(unwrap_ts_wrappers(value), Expression::Identifier(_)) {
            return None;
        }
        let nested = built(self, value).is_some_and(|built| built.executors().next().is_some());
        if nested {
            // Only `{ query: tx }` is followed as an object inside this one.
            return self.query_holder(value).map(Held::Holder);
        }
        Some(held)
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
        // `const { query, ...rest } = options` leaves no `query` in `rest`.
        let rest = resolve_tracked_expr(self, value).map(|rest| rest.origin);
        if matches!(&rest, Some(ExecutorOrigin::Rest(_, keys)) if keys.iter().any(|k| k == key)) {
            return Later::Keeps;
        }
        match unwrap_ts_wrappers(value) {
            // `...undefined` and `...null` set nothing.
            Expression::NullLiteral(_) => Later::Keeps,
            Expression::Identifier(id) if id.name == "undefined" => Later::Keeps,
            Expression::ObjectExpression(object) => self.later(&object.properties, key),
            Expression::ConditionalExpression(choice) => self
                .spread_sets(&choice.consequent, key)
                .either(self.spread_sets(&choice.alternate, key)),
            Expression::LogicalExpression(logical) if logical.operator == LogicalOperator::And => {
                Later::Keeps.either(self.spread_sets(&logical.right, key))
            }
            value => {
                match self.spread_fields(value) {
                    Some(fields) => fields.iter().find(|(name, _)| name == key).map_or(
                        Later::Keeps,
                        |(_, held)| match held {
                            Held::Executor(_) if self.changed(value) => Later::Unread,
                            held => self.replaces(held),
                        },
                    ),
                    None => match self.module_object(value) {
                        Some(names) if !names.contains(key) => Later::Keeps,
                        _ => Later::Unread,
                    },
                }
            }
        }
    }
}
