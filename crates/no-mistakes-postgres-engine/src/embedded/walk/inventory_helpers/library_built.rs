//! An object literal as the rules judge it, the same whether it is written at
//! the call or built once by an earlier `const`.

use super::body::{BodyWalker, ScopeBinding, TrackedBinding};
use super::body_alias::resolve_tracked_expr;
use super::model::ExecutorOrigin;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};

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
    /// What is spread: a tracked value, or an object built once.
    Spread(Option<TrackedBinding>, Option<Literal>),
}

#[derive(Clone)]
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
        let properties = object.properties.iter().map(|property| match property {
            ObjectPropertyKind::ObjectProperty(p) => {
                let key = p.key.static_name().filter(|_| !p.key.is_computed());
                let key = key.and_then(|key| key.as_str().map(str::to_owned));
                Property::Keyed(key, value(walker, &p.value))
            }
            ObjectPropertyKind::SpreadProperty(spread) => Property::Spread(
                resolve_tracked_expr(walker, &spread.argument),
                built(walker, &spread.argument),
            ),
            ObjectPropertyKind::MethodProperty(_) => Property::Keyed(None, Value::Other),
        });
        Self(properties.collect())
    }

    /// The literal of a `const` worth remembering: one that holds an executor
    /// and nothing that runs.
    pub(super) fn held(walker: &BodyWalker<'_, '_>, object: &ObjectExpression<'_>) -> Option<Self> {
        let simple = object.properties.iter().all(|property| match property {
            ObjectPropertyKind::SpreadProperty(spread) => {
                resolve_tracked_expr(walker, &spread.argument).is_some()
            }
            ObjectPropertyKind::MethodProperty(_) => false,
            ObjectPropertyKind::ObjectProperty(p) => {
                !p.key.is_computed()
                    && p.key.static_name().is_some()
                    && (resolve_tracked_expr(walker, &p.value).is_some()
                        || matches!(
                            unwrap_ts_wrappers(&p.value),
                            Expression::Identifier(_)
                                | Expression::StringLiteral(_)
                                | Expression::NumericLiteral(_)
                                | Expression::BooleanLiteral(_)
                        ))
            }
        });
        let literal = Self::of(walker, object);
        (simple && !literal.executors().is_empty()).then_some(literal)
    }

    pub(super) fn executors(&self) -> Vec<ExecutorOrigin> {
        let mut out = Vec::new();
        for property in &self.0 {
            match property {
                Property::Keyed(_, Value::Executor { binding, .. })
                | Property::Spread(Some(binding), _) => out.push(binding.origin.clone()),
                Property::Spread(None, Some(spread)) => out.extend(spread.executors()),
                _ => {}
            }
        }
        out
    }

    /// The later property wins; a spread after the winner may override it.
    pub(super) fn query(&self) -> Query {
        let mut spread = Vec::new();
        for property in self.0.iter().rev() {
            match property {
                Property::Keyed(Some(key), value) if key == "query" => {
                    if let Value::Executor { binding, .. } = value {
                        spread.push(binding.clone());
                    }
                    break;
                }
                Property::Spread(Some(binding), _) => spread.push(query_of(binding.clone())),
                Property::Spread(None, Some(built)) => match built.query() {
                    Query::One(binding) => spread.push(binding),
                    Query::Many(bindings) => spread.extend(bindings),
                    Query::Missing => {}
                },
                _ => {}
            }
        }
        match spread.len() {
            0 => Query::Missing,
            1 => Query::One(spread.remove(0)),
            _ => Query::Many(spread),
        }
    }
}

pub(super) fn value(walker: &BodyWalker<'_, '_>, value: &Expression<'_>) -> Value {
    let value = unwrap_ts_wrappers(value);
    if matches!(
        value,
        Expression::NumericLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::TemplateLiteral(_)
    ) {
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

/// The literal behind a name bound to an object built once.
pub(super) fn built(walker: &BodyWalker<'_, '_>, value: &Expression<'_>) -> Option<Literal> {
    let Expression::Identifier(id) = unwrap_ts_wrappers(value) else {
        return None;
    };
    match walker.lookup_binding(id.name.as_str()) {
        Some(ScopeBinding::Options(literal)) => Some(literal.clone()),
        _ => None,
    }
}

/// The literal a value is, written here or built earlier.
pub(super) fn literal(walker: &BodyWalker<'_, '_>, value: &Expression<'_>) -> Option<Literal> {
    match unwrap_ts_wrappers(value) {
        Expression::ObjectExpression(object) => Some(Literal::of(walker, object)),
        value => built(walker, value),
    }
}

/// The `query` of an options parameter passed whole.
pub(super) fn query_of(mut binding: TrackedBinding) -> TrackedBinding {
    if let ExecutorOrigin::Param(i) | ExecutorOrigin::Rest(i, _) = binding.origin {
        binding.origin = ExecutorOrigin::ParamProp(i, "query".into());
    }
    binding
}

/// The executors of every object built once that `value` is, or spreads.
pub(super) fn built_executors(
    walker: &BodyWalker<'_, '_>,
    value: &Expression<'_>,
) -> Vec<ExecutorOrigin> {
    match unwrap_ts_wrappers(value) {
        Expression::ObjectExpression(object) => object
            .properties
            .iter()
            .filter_map(|property| match property {
                ObjectPropertyKind::SpreadProperty(spread) => Some(&spread.argument),
                _ => None,
            })
            .flat_map(|spread| built_executors(walker, spread))
            .collect(),
        value => built(walker, value).map_or_else(Vec::new, |literal| literal.executors()),
    }
}
