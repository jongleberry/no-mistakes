use super::{
    unwrap_ts_wrappers, with_const_init, Expression, FxHashSet, ObjectBindings, ObjectExpression,
    ObjectPropertyKind, RetentionValue,
};
use no_mistakes_ts_facts::ast::property_key_name;
use RetentionValue::{Bounded, Unbounded, Unknown};

// Missing keys preserve earlier evidence on spread. A present undefined
// overwrites it. Either age or count can independently prove a bound.
#[derive(Default)]
struct Bounds {
    count: Option<RetentionValue>,
    age: Option<RetentionValue>,
}

impl Bounds {
    fn unknown() -> Self {
        Self {
            count: Some(Unknown),
            age: Some(Unknown),
        }
    }

    fn set(&mut self, key: Option<&str>, value: RetentionValue) {
        match key {
            Some("count") => self.count = Some(value),
            Some("age") => self.age = Some(value),
            None => *self = Self::unknown(),
            _ => {}
        }
    }
}

pub(super) fn classify(
    object: &ObjectExpression<'_>,
    bindings: &ObjectBindings<'_>,
    active: &mut FxHashSet<u32>,
) -> RetentionValue {
    let bounds = read(object, bindings, active);
    match (bounds.count, bounds.age) {
        (Some(Bounded), _) | (_, Some(Bounded)) => Bounded,
        (Some(Unknown), _) | (_, Some(Unknown)) => Unknown,
        _ => Unbounded,
    }
}

fn read(
    object: &ObjectExpression<'_>,
    bindings: &ObjectBindings<'_>,
    active: &mut FxHashSet<u32>,
) -> Bounds {
    let mut out = Bounds::default();
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                let key = property_key_name(&property.key);
                if matches!(key.as_deref(), Some(name) if name != "count" && name != "age") {
                    continue;
                }
                let value = bound(&property.value, bindings, active);
                out.set(key.as_deref(), value);
            }
            ObjectPropertyKind::MethodProperty(property) => {
                out.set(property_key_name(&property.key).as_deref(), Unknown);
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                let next = spread_bounds(&spread.argument, bindings, active);
                out.count = next.count.or(out.count);
                out.age = next.age.or(out.age);
            }
        }
    }
    out
}

fn bound(
    expr: &Expression<'_>,
    bindings: &ObjectBindings<'_>,
    active: &mut FxHashSet<u32>,
) -> RetentionValue {
    match unwrap_ts_wrappers(expr) {
        Expression::NumericLiteral(_) => Bounded,
        Expression::NullLiteral(_) => Unbounded,
        Expression::Identifier(id) if id.name == "undefined" => Unbounded,
        Expression::Identifier(id) => with_const_init(id, bindings, active, bound, Unknown),
        _ => Unknown,
    }
}

fn spread_bounds(
    expr: &Expression<'_>,
    bindings: &ObjectBindings<'_>,
    active: &mut FxHashSet<u32>,
) -> Bounds {
    match unwrap_ts_wrappers(expr) {
        Expression::ObjectExpression(object) => read(object, bindings, active),
        Expression::Identifier(id) => {
            with_const_init(id, bindings, active, spread_bounds, Bounds::unknown())
        }
        _ => Bounds::unknown(),
    }
}
