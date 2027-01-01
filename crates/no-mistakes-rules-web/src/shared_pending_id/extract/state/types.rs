//! Initializer and TypeScript type classification for `useState` calls.

use super::super::expr::{is_bool_literal, unwrap_expr};
use oxc_ast::ast::{CallExpression, Expression, TSSignature, TSType, TSTypeName};

pub(super) fn is_collection_init(call: &CallExpression<'_>) -> bool {
    if let Some(type_args) = &call.type_arguments {
        if type_args.params.iter().any(is_collection_type) {
            return true;
        }
    }
    call.arguments
        .first()
        .and_then(|a| a.as_expression())
        .is_some_and(is_collection_expr)
}

fn is_collection_expr(expr: &Expression<'_>) -> bool {
    match unwrap_expr(expr) {
        Expression::NewExpression(n) => matches!(
            unwrap_expr(&n.callee),
            Expression::Identifier(id) if matches!(id.name.as_str(), "Set" | "Map" | "WeakSet" | "WeakMap")
        ),
        Expression::ObjectExpression(_) | Expression::ArrayExpression(_) => true,
        Expression::ArrowFunctionExpression(arrow) => {
            arrow.body.as_expression().is_some_and(is_collection_expr)
        }
        _ => false,
    }
}

fn is_collection_type(ty: &TSType<'_>) -> bool {
    match ty {
        TSType::TSTypeReference(r) => match &r.type_name {
            TSTypeName::IdentifierReference(id) => {
                if matches!(
                    id.name.as_str(),
                    "Set"
                        | "ReadonlySet"
                        | "Map"
                        | "ReadonlyMap"
                        | "Record"
                        | "Array"
                        | "ReadonlyArray"
                ) {
                    return true;
                }
                id.name == "Readonly"
                    && r.type_arguments
                        .as_ref()
                        .is_some_and(|args| args.params.iter().any(is_collection_type))
            }
            _ => false,
        },
        TSType::TSArrayType(_) | TSType::TSTupleType(_) => true,
        TSType::TSTypeLiteral(lit) => lit
            .members
            .iter()
            .any(|m| matches!(m, TSSignature::TSIndexSignature(_))),
        TSType::TSUnionType(u) => u.types.iter().any(is_collection_type),
        _ => false,
    }
}

pub(super) fn is_bool_init(call: &CallExpression<'_>) -> bool {
    if let Some(arg) = call.arguments.first().and_then(|a| a.as_expression()) {
        if is_bool_literal(arg) {
            return true;
        }
    }
    call.type_arguments.as_ref().is_some_and(|args| {
        args.params
            .iter()
            .any(|ty| matches!(ty, TSType::TSBooleanKeyword(_)))
    })
}
