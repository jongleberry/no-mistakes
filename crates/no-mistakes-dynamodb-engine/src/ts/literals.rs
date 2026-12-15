use no_mistakes_ts_facts::ast::{js_literal, property_key_name, template_quasi_text};
use oxc_ast::ast::{
    ArrayExpressionElement, Expression, ObjectPropertyKind, PropertyKey, UnaryOperator,
};
use rustc_hash::FxHashMap;

/// Owned static representation of a TS constant expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StaticExpr {
    Str(String),
    Bool(bool),
    Num(u64),
    Object {
        fields: Vec<(String, StaticExpr)>,
        has_spread: bool,
        pk_literal: Option<String>,
    },
    Array {
        items: Vec<StaticExpr>,
        has_spread: bool,
    },
    Undefined,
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
        Expression::ObjectExpression(obj) => {
            let mut fields = Vec::new();
            let mut has_spread = false;
            let mut pk_literal = None;
            for prop in &obj.properties {
                let ObjectPropertyKind::ObjectProperty(prop) = prop else {
                    has_spread = true;
                    continue;
                };
                let Some(k) = prop_key_name(&prop.key) else {
                    has_spread = true;
                    continue;
                };
                let val = capture_static_expr(&prop.value, bindings);
                if pk_literal.is_none() && matches!(k.as_str(), "pk" | "PK" | "partitionKey") {
                    pk_literal = extract_attr_s(&val);
                }
                fields.push((k, val));
            }
            StaticExpr::Object {
                fields,
                has_spread,
                pk_literal,
            }
        }
        Expression::ArrayExpression(arr) => {
            let mut items = Vec::new();
            let mut has_spread = false;
            for el in &arr.elements {
                match el {
                    ArrayExpressionElement::SpreadElement(_) => has_spread = true,
                    other => {
                        if let Some(e) = other.as_expression() {
                            items.push(capture_static_expr(e, bindings));
                        } else {
                            has_spread = true;
                        }
                    }
                }
            }
            StaticExpr::Array { items, has_spread }
        }
        _ => StaticExpr::Dynamic,
    }
}

fn unwrap_ast<'a>(mut expr: &'a Expression<'a>) -> &'a Expression<'a> {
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
        StaticExpr::Object { fields, .. } => {
            fields
                .iter()
                .find(|(k, _)| k == "S")
                .and_then(|(_, v)| match v {
                    StaticExpr::Str(s) => Some(s.clone()),
                    _ => None,
                })
        }
        _ => None,
    }
}

pub(super) fn canonical_fingerprint(val: &StaticExpr) -> Option<String> {
    static_expr_to_json(val).and_then(|json| serde_json::to_string(&json).ok())
}

fn static_expr_to_json(val: &StaticExpr) -> Option<serde_json::Value> {
    match val {
        StaticExpr::Str(s) => Some(serde_json::Value::String(s.clone())),
        StaticExpr::Bool(b) => Some(serde_json::Value::Bool(*b)),
        StaticExpr::Num(n) => Some(serde_json::Value::Number((*n).into())),
        StaticExpr::Array {
            items,
            has_spread: false,
        } => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(static_expr_to_json(item)?);
            }
            Some(serde_json::Value::Array(out))
        }
        StaticExpr::Object {
            fields,
            has_spread: false,
            ..
        } => {
            let mut sorted = std::collections::BTreeMap::new();
            for (k, v) in fields {
                sorted.insert(k.clone(), static_expr_to_json(v)?);
            }
            Some(serde_json::Value::Object(sorted.into_iter().collect()))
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
