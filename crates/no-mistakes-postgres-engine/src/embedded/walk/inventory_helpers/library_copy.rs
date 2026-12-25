//! A copy of an object built once, `const next = { ...settings }`, given to the
//! library.

use super::body::{BodyWalker, TrackedBinding};
use super::body_alias::resolve_tracked_expr;
use super::body_proof::Held;
use super::body_spread::Fields;
use super::library_built::{built, query_of, value, Built, Literal, Property, Query, Value};
use super::model::ExecutorOrigin;
use oxc_ast::ast::{CallExpression, Expression, ObjectExpression, ObjectPropertyKind};

impl Literal {
    pub(super) fn of<'a>(walker: &BodyWalker<'a, '_>, object: &ObjectExpression<'a>) -> Self {
        let properties = object
            .properties
            .iter()
            .flat_map(|property| match property {
                ObjectPropertyKind::ObjectProperty(p) => {
                    let key = p.key.static_name().filter(|_| !p.key.is_computed());
                    let key = key.and_then(|key| key.as_str().map(str::to_owned));
                    vec![Property::Keyed(key, value(walker, &p.value))]
                }
                ObjectPropertyKind::SpreadProperty(spread) => {
                    if let Some(inner) = built(walker, &spread.argument) {
                        built_properties(walker, &spread.argument, inner)
                    } else {
                        vec![Property::Spread(resolve_tracked_expr(
                            walker,
                            &spread.argument,
                        ))]
                    }
                }
                ObjectPropertyKind::MethodProperty(_) => vec![Property::Keyed(None, Value::Other)],
            });
        Self(properties.collect())
    }

    /// The later property wins; a spread after the winner may override it.
    pub(super) fn query(&self) -> Query {
        let mut found = Vec::new();
        let mut iter = self.0.iter().rev();
        while let Some(property) = iter.next() {
            match property {
                Property::Keyed(Some(key), value) if key == "query" => {
                    if let Value::Executor { binding, .. } = value {
                        found.push(binding.clone());
                    } else if found.is_empty() {
                        for earlier in iter {
                            match earlier {
                                Property::Keyed(Some(k), Value::Executor { binding, .. })
                                    if k == "query" =>
                                {
                                    found.push(binding.clone());
                                }
                                Property::Spread(Some(binding))
                                    if !matches!(&binding.origin, ExecutorOrigin::Rest(_, taken)
                                        if taken.iter().any(|k| k == "query")) =>
                                {
                                    found.push(query_of(binding.clone()));
                                }
                                _ => {}
                            }
                        }
                        if !found.is_empty() {
                            return Query::Many(found);
                        }
                    }
                    break;
                }
                // A rest that took `query` out cannot put it back.
                Property::Spread(Some(binding))
                    if !matches!(&binding.origin, ExecutorOrigin::Rest(_, taken)
                        if taken.iter().any(|key| key == "query")) =>
                {
                    found.push(query_of(binding.clone()));
                }
                _ => {}
            }
        }
        match found.len() {
            0 => Query::Missing,
            1 => Query::One(found.remove(0)),
            _ => Query::Many(found),
        }
    }
}

/// The properties of an object whose fields are known. What is known to be another
/// executor says as little about the followed one as a literal does.
pub(super) fn properties(fields: &Fields) -> Vec<Property> {
    let property = |(key, held): &(String, Held)| {
        let value = match held {
            Held::Executor(binding) => Value::Executor {
                binding: binding.clone(),
                member: false,
            },
            Held::Another => Value::Literal,
            Held::Holder(_) | Held::Unread => Value::Other,
        };
        Property::Keyed(Some(key.clone()), value)
    };
    fields.iter().map(property).collect()
}

/// The properties and earlier spreads of a built object as seen at `value`.
pub(super) fn built_properties<'a>(
    walker: &BodyWalker<'a, '_>,
    value: &Expression<'a>,
    built: &Built,
) -> Vec<Property> {
    let mut out: Vec<Property> = built
        .spreads
        .iter()
        .map(|(binding, excluded)| {
            let mut binding = binding.clone();
            binding.origin = super::body_options_build::with_excluded(binding.origin, excluded);
            Property::Spread(Some(binding))
        })
        .collect();
    let fields = walker
        .spread_fields(value)
        .unwrap_or_else(|| built.fields.clone());
    out.extend(properties(&fields));
    out
}

/// The executors that `value` names through a copy. A call that does not follow
/// them is a gap at the copy, which is where an unread copy is reported.
pub(super) fn copied(walker: &BodyWalker<'_, '_>, value: &Expression<'_>) -> Vec<TrackedBinding> {
    built(walker, value)
        .filter(|built| !built.plain)
        .into_iter()
        .flat_map(Built::all_executors)
        .filter(|binding| binding.gap.is_some())
        .cloned()
        .collect()
}

impl<'a> BodyWalker<'a, '_> {
    /// Leave a gap for each executor that `call` receives through a copy.
    pub(super) fn mark_copied(&mut self, call: &CallExpression<'a>) -> bool {
        let values = call.arguments.iter().filter_map(|a| a.as_expression());
        let copied: Vec<_> = values.flat_map(|value| copied(self, value)).collect();
        let found = !copied.is_empty();
        for binding in copied {
            self.mark_unresolved(binding, call.span);
        }
        found
    }
}
