//! An object literal as the rules judge it: written at the call, or built once by
//! an earlier `const` with known properties.

use super::body::{BodyWalker, ScopeBinding, TrackedBinding};
use super::body_alias::resolve_tracked_expr;
use super::body_proof::Held;
use super::body_spread::{static_name, Fields};
use super::library_copy::{properties, written};
use super::model::ExecutorOrigin;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};

/// What an earlier `const` object holds.
#[derive(Clone)]
pub(super) struct Built {
    pub fields: Fields,
    /// Nothing but the transaction by name and string, numeric, or boolean
    /// literals (`null` and templates are not plain). `copied` leaves such an
    /// object out: it is not treated as a copy.
    pub plain: bool,
    /// Where its name is declared.
    pub declared: u32,
}

impl Built {
    pub(super) fn new(declared: u32, object: &ObjectExpression<'_>, fields: Fields) -> Self {
        let written = |property: &ObjectPropertyKind<'_>| match property {
            ObjectPropertyKind::ObjectProperty(p) => match unwrap_ts_wrappers(&p.value) {
                Expression::Identifier(_) => static_name(&p.key).is_some_and(|key| {
                    let held =
                        |(name, held): &(String, Held)| *name == key && held.executor().is_some();
                    fields.iter().any(held)
                }),
                Expression::StringLiteral(_)
                | Expression::NumericLiteral(_)
                | Expression::BooleanLiteral(_) => true,
                _ => false,
            },
            _ => false,
        };
        let plain = object.properties.iter().all(written);
        let mut built = Self {
            fields,
            plain,
            declared,
        };
        let holds = built.executors().next().is_some();
        built.plain &= holds;
        built
    }

    /// Each property that holds an executor, itself or in an object of its own.
    pub(super) fn executors(&self) -> impl Iterator<Item = (&String, &TrackedBinding)> {
        self.fields
            .iter()
            .filter_map(|(key, held)| Some((key, held.any_executor()?)))
    }
}

pub(super) enum Value {
    /// Says nothing about the followed executor: text, a number, a boolean, `null`,
    /// or, in an object with known properties, a value known to be another executor.
    Literal,
    Executor {
        binding: TrackedBinding,
        member: bool,
    },
    Other,
}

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
    pub(super) fn of<'a>(walker: &BodyWalker<'a, '_>, object: &ObjectExpression<'a>) -> Self {
        let properties = object
            .properties
            .iter()
            .flat_map(|property| match property {
                ObjectPropertyKind::ObjectProperty(p) => {
                    let key = p.key.static_name().filter(|_| !p.key.is_computed());
                    let key = key.and_then(|key| key.as_str().map(str::to_owned));
                    vec![written(walker, key, &p.value)]
                }
                ObjectPropertyKind::SpreadProperty(spread) => {
                    match walker.spread_fields(&spread.argument) {
                        Some(fields) => properties(&fields),
                        None => vec![Property::Spread(resolve_tracked_expr(
                            walker,
                            &spread.argument,
                        ))],
                    }
                }
                ObjectPropertyKind::MethodProperty(_) => vec![Property::Keyed(None, Value::Other)],
            });
        Self(properties.collect())
    }

    /// The later property wins; a spread after the winner may override it.
    pub(super) fn query(&self) -> Query {
        let mut found = Vec::new();
        for property in self.0.iter().rev() {
            match property {
                Property::Keyed(Some(key), value) if key == "query" => match value {
                    Value::Executor { binding, .. } => {
                        found.push(binding.clone());
                        break;
                    }
                    Value::Literal => break,
                    // It may be made from the transaction that stands before it.
                    Value::Other => {}
                },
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

/// The literal a value is: written here, or built earlier with known properties.
pub(super) fn literal<'a>(walker: &BodyWalker<'a, '_>, value: &Expression<'a>) -> Option<Literal> {
    if let Expression::ObjectExpression(object) = unwrap_ts_wrappers(value) {
        return Some(Literal::of(walker, object));
    }
    let built = built(walker, value)?;
    Some(Literal(properties(&built.fields)))
}

/// The `query` of an options parameter passed whole.
pub(super) fn query_of(mut binding: TrackedBinding) -> TrackedBinding {
    if let ExecutorOrigin::Param(i) | ExecutorOrigin::Rest(i, _) = binding.origin {
        binding.origin = ExecutorOrigin::ParamProp(i, "query".into());
    }
    binding
}
