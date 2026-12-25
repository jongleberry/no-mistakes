//! An object literal as the rules judge it: written at the call, or a plain one
//! built once by an earlier `const`.

use super::body::{BodyWalker, ScopeBinding, TrackedBinding};
use super::body_alias::resolve_tracked_expr;
use super::model::ExecutorOrigin;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};

/// What an earlier `const` object holds.
#[derive(Clone)]
pub(super) struct Built {
    pub fields: Vec<(String, TrackedBinding)>,
    /// Tracked spreads with the keys overwritten after each spread.
    pub spreads: Vec<(TrackedBinding, Vec<String>)>,
    pub properties: Vec<Property>,
    /// Nothing but the transaction and literals.
    pub plain: bool,
}

#[derive(Clone)]
pub(super) enum Value {
    /// Text, a number, a boolean or `null`: a key or a label.
    Literal,
    Executor {
        binding: TrackedBinding,
        member: bool,
    },
    Other,
}

#[derive(Clone)]
pub(super) enum Property {
    /// `None` is a computed key or a method.
    Keyed(Option<String>, Value),
    /// The tracked value that is spread, if it is one.
    Spread(Option<TrackedBinding>),
}

pub(super) struct Literal(pub Vec<Property>);

/// Which transaction the callback of `transaction(object, callback)` joins.
pub(super) enum Query {
    One(TrackedBinding),
    /// More than one property can supply it, and the values decide which.
    Many(Vec<TrackedBinding>),
    Missing,
}

impl Literal {
    pub(super) fn of(walker: &BodyWalker<'_, '_>, object: &ObjectExpression<'_>) -> Self {
        let mut properties = Vec::new();
        for property in &object.properties {
            match property {
                ObjectPropertyKind::ObjectProperty(p) => {
                    let key = p.key.static_name().filter(|_| !p.key.is_computed());
                    let key = key.and_then(|key| key.as_str().map(str::to_owned));
                    properties.push(Property::Keyed(key, value(walker, &p.value)));
                }
                ObjectPropertyKind::SpreadProperty(spread) => {
                    if let Some(inner) = built(walker, &spread.argument) {
                        properties.extend(inner.properties.iter().cloned());
                    } else {
                        properties.push(Property::Spread(resolve_tracked_expr(
                            walker,
                            &spread.argument,
                        )));
                    }
                }
                ObjectPropertyKind::MethodProperty(_) => {
                    properties.push(Property::Keyed(None, Value::Other));
                }
            }
        }
        Self(properties)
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
                        // A later non-executor `query` overrides earlier tracked ones,
                        // so mark the overridden executors unresolved instead of dropping them.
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

/// Text beside the statement is a key or a label: the library runs one
/// statement, and the configuration says which.
pub(super) fn is_literal(value: &Expression<'_>) -> bool {
    matches!(
        value,
        Expression::NumericLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::TemplateLiteral(_)
    )
}

pub(super) fn value(walker: &BodyWalker<'_, '_>, value: &Expression<'_>) -> Value {
    let value = unwrap_ts_wrappers(value);
    if is_literal(value) {
        return Value::Literal;
    }
    match resolve_tracked_expr(walker, value) {
        Some(binding) => Value::Executor {
            binding,
            member: matches!(value, Expression::StaticMemberExpression(_)),
        },
        None => Value::Other,
    }
}

/// What the name of an object built once holds.
pub(super) fn built<'w>(
    walker: &'w BodyWalker<'_, '_>,
    value: &Expression<'_>,
) -> Option<&'w Built> {
    let Expression::Identifier(id) = unwrap_ts_wrappers(value) else {
        return None;
    };
    match walker.lookup_binding(id.name.as_str()) {
        Some(ScopeBinding::Options(built)) => Some(built),
        _ => None,
    }
}

/// The literal a value is: written here, or a plain one built earlier.
pub(super) fn literal(walker: &BodyWalker<'_, '_>, value: &Expression<'_>) -> Option<Literal> {
    if let Expression::ObjectExpression(object) = unwrap_ts_wrappers(value) {
        return Some(Literal::of(walker, object));
    }
    let built = built(walker, value).filter(|built| built.plain)?;
    Some(Literal(built.properties.clone()))
}

/// The literal a value is for `transaction(options, cb)`, including non-plain built objects.
pub(super) fn transaction_literal(
    walker: &BodyWalker<'_, '_>,
    value: &Expression<'_>,
) -> Option<Literal> {
    if let Expression::ObjectExpression(object) = unwrap_ts_wrappers(value) {
        return Some(Literal::of(walker, object));
    }
    built(walker, value).map(|built| Literal(built.properties.clone()))
}

/// The `query` of an options parameter passed whole.
pub(super) fn query_of(mut binding: TrackedBinding) -> TrackedBinding {
    if let ExecutorOrigin::Param(i) | ExecutorOrigin::Rest(i, _) = binding.origin {
        binding.origin = ExecutorOrigin::ParamProp(i, "query".into());
    }
    binding
}
