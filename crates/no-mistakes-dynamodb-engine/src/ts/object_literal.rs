//! Object literals and the spreads inside them.

use super::literals::{
    capture_static_expr, extract_attr_s, prop_key_name, unwrap_ast, ConstBindings, ObjectEntry,
    StaticExpr,
};
use oxc_ast::ast::{Expression, LogicalOperator, ObjectExpression, ObjectPropertyKind};

pub(super) fn capture_object_expr(
    obj: &ObjectExpression<'_>,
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
                        entries.push(
                            spread_alternatives(&spread.argument, bindings)
                                .map_or(ObjectEntry::DynamicSpread, ObjectEntry::Choice),
                        );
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

/// The properties that a conditional spread can add, one list per path.
/// `None` when a path spreads a value whose keys are unknown.
fn spread_alternatives(
    expr: &Expression<'_>,
    bindings: &ConstBindings,
) -> Option<Vec<Vec<ObjectEntry>>> {
    match unwrap_ast(expr) {
        Expression::LogicalExpression(logical) if logical.operator == LogicalOperator::And => {
            // Spreading the falsy left side adds nothing.
            let mut paths = vec![Vec::new()];
            paths.extend(spread_alternatives(&logical.right, bindings)?);
            Some(paths)
        }
        Expression::ConditionalExpression(conditional) => {
            let mut paths = spread_alternatives(&conditional.consequent, bindings)?;
            paths.extend(spread_alternatives(&conditional.alternate, bindings)?);
            Some(paths)
        }
        value => match capture_static_expr(value, bindings) {
            StaticExpr::Object { entries, .. } => Some(vec![entries]),
            StaticExpr::Undefined | StaticExpr::Null | StaticExpr::Bool(_) => {
                Some(vec![Vec::new()])
            }
            _ => None,
        },
    }
}

fn compute_pk_literal(entries: &[ObjectEntry]) -> Option<String> {
    let mut pk = None;
    for entry in entries {
        match entry {
            ObjectEntry::DynamicSpread | ObjectEntry::Choice(_) => pk = None,
            ObjectEntry::Prop(k, val) if matches!(k.as_str(), "pk" | "PK" | "partitionKey") => {
                pk = extract_attr_s(val);
            }
            ObjectEntry::Prop(_, _) => {}
        }
    }
    pk
}
