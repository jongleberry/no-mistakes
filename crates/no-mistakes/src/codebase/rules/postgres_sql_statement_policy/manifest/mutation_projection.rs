use super::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrayExpression, BindingPattern, CallExpression, Expression, ObjectPropertyKind, PropertyKey,
};
use oxc_semantic::{Scoping, SymbolId};
use std::collections::{HashMap, HashSet};

pub(super) enum Shape {
    Scalars,
    Fields(HashSet<String>),
    Unknown,
}

fn scalar(e: &Expression<'_>) -> bool {
    matches!(
        unwrap_ts_wrappers(e),
        Expression::StringLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::BooleanLiteral(_)
    )
}

/// Only fields known to be scalar on every input row can break sharing.
pub(super) fn shape(a: &ArrayExpression<'_>) -> Shape {
    if a.elements
        .iter()
        .all(|e| e.as_expression().is_some_and(scalar))
    {
        return Shape::Scalars;
    }
    let mut common: Option<HashSet<String>> = None;
    for e in &a.elements {
        let Some(Expression::ObjectExpression(obj)) = e.as_expression().map(unwrap_ts_wrappers)
        else {
            return Shape::Unknown;
        };
        let mut fields = HashSet::new();
        for prop in &obj.properties {
            let ObjectPropertyKind::ObjectProperty(p) = prop else {
                return Shape::Unknown;
            };
            let PropertyKey::StaticIdentifier(key) = &p.key else {
                return Shape::Unknown;
            };
            if scalar(&p.value) {
                fields.insert(key.name.to_string());
            } else {
                fields.remove(key.name.as_str());
            }
        }
        if let Some(set) = &mut common {
            set.retain(|key| fields.contains(key));
        } else {
            common = Some(fields);
        }
    }
    Shape::Fields(common.unwrap_or_default())
}

pub(super) fn copy_receiver(expr: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::ArrayExpression(_) => true,
        Expression::CallExpression(call) => {
            let Expression::StaticMemberExpression(m) = unwrap_ts_wrappers(&call.callee) else {
                return false;
            };
            matches!(
                m.property.name.as_str(),
                "slice"
                    | "map"
                    | "filter"
                    | "flatMap"
                    | "concat"
                    | "toSorted"
                    | "toReversed"
                    | "toSpliced"
                    | "with"
            )
        }
        _ => false,
    }
}

pub(super) fn fresh(
    call: &CallExpression<'_>,
    scope: &Scoping,
    arrays: &HashMap<SymbolId, Shape>,
) -> bool {
    let Expression::StaticMemberExpression(m) = unwrap_ts_wrappers(&call.callee) else {
        return false;
    };
    if m.property.name != "map" {
        return false;
    }
    let Expression::Identifier(root) = unwrap_ts_wrappers(&m.object) else {
        return false;
    };
    let Some(shape) = scope
        .get_reference(root.reference_id())
        .symbol_id()
        .and_then(|s| arrays.get(&s))
    else {
        return false;
    };
    let Some(Expression::ArrowFunctionExpression(cb)) =
        call.arguments.first().and_then(|a| a.as_expression())
    else {
        return false;
    };
    let Some(BindingPattern::BindingIdentifier(row)) = cb.params.items.first().map(|p| &p.pattern)
    else {
        return false;
    };
    let Some(Expression::ObjectExpression(obj)) = cb.get_expression().map(unwrap_ts_wrappers)
    else {
        return false;
    };
    let is_row = |expr: &Expression<'_>| {
        matches!(unwrap_ts_wrappers(expr), Expression::Identifier(id)
            if scope.get_reference(id.reference_id()).symbol_id() == row.symbol_id.get())
    };
    obj.properties.iter().all(|prop| {
        let ObjectPropertyKind::ObjectProperty(p) = prop else {
            return false;
        };
        let value = unwrap_ts_wrappers(&p.value);
        scalar(value)
            || match shape {
                Shape::Scalars => is_row(value),
                Shape::Fields(fields) => matches!(value, Expression::StaticMemberExpression(field)
                if is_row(&field.object) && fields.contains(field.property.name.as_str())),
                Shape::Unknown => false,
            }
    })
}
