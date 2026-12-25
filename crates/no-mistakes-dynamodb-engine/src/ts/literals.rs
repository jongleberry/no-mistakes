use no_mistakes_ts_facts::ast::{js_literal, property_key_name, template_quasi_text};
use oxc_ast::ast::{
    ArrayExpressionElement, Expression, ObjectPropertyKind, PropertyKey, UnaryOperator,
};
use rustc_hash::FxHashMap;

/// Ordered property or unresolved spread inside a statically captured JS/TS object literal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObjectEntry {
    Prop(String, StaticExpr),
    DynamicSpread,
}

/// Owned static representation of a TS constant expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StaticExpr {
    Str(String),
    Bool(bool),
    Num(u64),
    Object {
        entries: Vec<ObjectEntry>,
        has_spread: bool,
        pk_literal: Option<String>,
    },
    Array {
        items: Vec<StaticExpr>,
        has_spread: bool,
    },
    Undefined,
    /// A literal `null`. Only an optional `FilterExpression` reads it as absent.
    Null,
    /// Empty where it was read last, but a write that runs at another time can follow.
    WrittenElsewhere,
    Dynamic,
}

pub type ConstBindings = FxHashMap<String, StaticExpr>;

pub fn capture_static_expr(expr: &Expression<'_>, bindings: &ConstBindings) -> StaticExpr {
    match unwrap_ast(expr) {
        Expression::StringLiteral(s) => StaticExpr::Str(js_literal(s).into_owned()),
        Expression::TemplateLiteral(t) if t.expressions.is_empty() => t
            .quasis
            .first()
            .map(|q| StaticExpr::Str(template_quasi_text(q).into_owned()))
            .unwrap_or(StaticExpr::Dynamic),
        Expression::BooleanLiteral(b) => StaticExpr::Bool(b.value),
        Expression::NullLiteral(_) => StaticExpr::Null,
        Expression::NumericLiteral(n) if n.value >= 0.0 && n.value.fract() == 0.0 => {
            StaticExpr::Num(n.value as u64)
        }
        Expression::UnaryExpression(u) if u.operator == UnaryOperator::Void => {
            StaticExpr::Undefined
        }
        Expression::Identifier(id) => {
            bindings.get(id.name.as_str()).cloned().unwrap_or_else(|| {
                if id.name == "undefined" {
                    StaticExpr::Undefined
                } else {
                    StaticExpr::Dynamic
                }
            })
        }
        Expression::ObjectExpression(obj) => capture_object_expr(obj, bindings),
        Expression::ArrayExpression(arr) => {
            let mut items = Vec::new();
            let mut has_spread = false;
            for el in &arr.elements {
                match el {
                    ArrayExpressionElement::SpreadElement(_) => has_spread = true,
                    other => match other.as_expression() {
                        Some(e) => items.push(capture_static_expr(e, bindings)),
                        None => has_spread = true,
                    },
                }
            }
            StaticExpr::Array { items, has_spread }
        }
        _ => StaticExpr::Dynamic,
    }
}

fn capture_object_expr(
    obj: &oxc_ast::ast::ObjectExpression<'_>,
    bindings: &ConstBindings,
) -> StaticExpr {
    let mut entries = Vec::new();
    let mut has_spread = false;
    for prop in &obj.properties {
        match prop {
            ObjectPropertyKind::SpreadProperty(spread) => {
                match capture_static_expr(&spread.argument, bindings) {
                    StaticExpr::Object {
                        entries: inner,
                        has_spread: inner_spread,
                        ..
                    } => {
                        entries.extend(inner);
                        has_spread |= inner_spread;
                    }
                    _ => {
                        entries.push(ObjectEntry::DynamicSpread);
                        has_spread = true;
                    }
                }
            }
            ObjectPropertyKind::ObjectProperty(prop) => match prop_key_name(&prop.key) {
                Some(k) => entries.push(ObjectEntry::Prop(
                    k,
                    capture_static_expr(&prop.value, bindings),
                )),
                None => {
                    entries.push(ObjectEntry::DynamicSpread);
                    has_spread = true;
                }
            },
            ObjectPropertyKind::MethodProperty(method) => match prop_key_name(&method.key) {
                Some(k) => entries.push(ObjectEntry::Prop(k, StaticExpr::Dynamic)),
                None => {
                    entries.push(ObjectEntry::DynamicSpread);
                    has_spread = true;
                }
            },
        }
    }
    let pk_literal = compute_pk_literal(&entries);
    StaticExpr::Object {
        entries,
        has_spread,
        pk_literal,
    }
}

fn compute_pk_literal(entries: &[ObjectEntry]) -> Option<String> {
    let mut pk = None;
    for entry in entries {
        match entry {
            ObjectEntry::DynamicSpread => pk = None,
            ObjectEntry::Prop(k, val) if matches!(k.as_str(), "pk" | "PK" | "partitionKey") => {
                pk = extract_attr_s(val);
            }
            ObjectEntry::Prop(_, _) => {}
        }
    }
    pk
}

pub(super) fn unwrap_ast<'s, 'a>(mut expr: &'s Expression<'a>) -> &'s Expression<'a> {
    for _ in 0..8 {
        match expr {
            Expression::ParenthesizedExpression(p) => expr = &p.expression,
            Expression::TSAsExpression(a) => expr = &a.expression,
            Expression::TSSatisfiesExpression(s) => expr = &s.expression,
            Expression::TSNonNullExpression(n) => expr = &n.expression,
            _ => break,
        }
    }
    expr
}

pub(super) fn prop_key_name(key: &PropertyKey<'_>) -> Option<String> {
    property_key_name(key).map(|cow| cow.into_owned())
}

pub(super) fn extract_attr_s(val: &StaticExpr) -> Option<String> {
    match val {
        StaticExpr::Str(s) => Some(s.clone()),
        StaticExpr::Object { entries, .. } => {
            let mut last_s = None;
            for entry in entries {
                match entry {
                    ObjectEntry::DynamicSpread => last_s = None,
                    ObjectEntry::Prop(k, StaticExpr::Str(s)) if k == "S" => {
                        last_s = Some(s.clone());
                    }
                    ObjectEntry::Prop(k, _) if k == "S" => last_s = None,
                    ObjectEntry::Prop(_, _) => {}
                }
            }
            last_s
        }
        _ => None,
    }
}

pub fn line_for_offset(source: &str, offset: usize) -> usize {
    let clamped = offset.min(source.len());
    source.as_bytes()[..clamped]
        .iter()
        .filter(|&&b| b == b'\n')
        .count()
        + 1
}
