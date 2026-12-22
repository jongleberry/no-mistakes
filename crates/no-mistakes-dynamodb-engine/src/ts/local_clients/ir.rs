use super::fn_body::collect_fn_return_exprs;
use super::types::{TypeHint, TypeIndex};
use super::{is_global_id, is_sdk_client_class, static_member_key, unwrap_keep_non_null};
use crate::ts::imports::TsDynamoImports;
use crate::ts::literals::prop_key_name;
use crate::ts::member_callee_path;
use oxc_ast::ast::{
    Argument, AssignmentTarget, ChainElement, Expression, ObjectExpression, ObjectMethodKind,
    ObjectPropertyKind,
};
use oxc_syntax::operator::{AssignmentOperator, LogicalOperator};
use rustc_hash::FxHashMap;

pub(super) type ClassCtx = Option<(u32, bool)>;

include!("ir_types.rs");

pub(super) fn expr_key_repr(
    expr: &Expression<'_>,
    bindings: &FxHashMap<u32, u32>,
) -> Option<String> {
    if let Some(k) = static_member_key(expr) {
        return Some(format!("lit:{k}"));
    }
    if let Expression::Identifier(id) = unwrap_keep_non_null(expr) {
        let bid = bindings.get(&id.span.start)?;
        return Some(format!("var:{bid}"));
    }
    None
}

pub(super) fn lower_expr(
    expr: &Expression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
) -> ClientIr {
    lower_expr_in_class(expr, imports, bindings, types, None)
}

pub(super) fn lower_expr_in_class(
    expr: &Expression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
    class_ctx: ClassCtx,
) -> ClientIr {
    if super::is_absence_literal(expr, bindings) {
        return ClientIr::Absence;
    }
    let cast = types.expr_cast_client_hint(expr);
    let inner = lower_expr_inner(
        unwrap_keep_non_null(expr),
        imports,
        bindings,
        types,
        class_ctx,
    );
    if cast.is_empty() {
        inner
    } else {
        ClientIr::CastClient(Box::new(inner), cast)
    }
}

fn lower_expr_inner(
    expr: &Expression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
    class_ctx: ClassCtx,
) -> ClientIr {
    match expr {
        Expression::TSNonNullExpression(n) => ClientIr::NonNull(Box::new(lower_expr_in_class(
            &n.expression,
            imports,
            bindings,
            types,
            class_ctx,
        ))),
        Expression::ChainExpression(c) => {
            lower_chain(&c.expression, false, imports, bindings, types, class_ctx)
        }
        Expression::AwaitExpression(a) => ClientIr::Await(Box::new(lower_expr_in_class(
            &a.argument,
            imports,
            bindings,
            types,
            class_ctx,
        ))),
        Expression::SequenceExpression(seq) => {
            seq.expressions.last().map_or(ClientIr::Other, |last| {
                lower_expr_in_class(last, imports, bindings, types, class_ctx)
            })
        }
        Expression::ThisExpression(_) => match class_ctx {
            Some((class_span, is_static)) => ClientIr::ThisClass {
                class_span,
                is_static,
            },
            None => ClientIr::Other,
        },
        Expression::NewExpression(_) => {
            if super::is_direct_client_init(expr, imports, bindings) {
                ClientIr::SdkClient
            } else {
                ClientIr::Other
            }
        }
        Expression::CallExpression(call) => {
            lower_call(call, call.optional, imports, bindings, types, class_ctx)
        }
        Expression::Identifier(id) => {
            if imports.custom_wrappers.contains(id.name.as_str()) {
                return ClientIr::Wrapper(id.name.as_str().to_owned());
            }
            bindings
                .get(&id.span.start)
                .copied()
                .map_or(ClientIr::Other, ClientIr::Ident)
        }
        Expression::StaticMemberExpression(m) => {
            if let Some(path) = member_callee_path(expr) {
                if imports.custom_wrappers.contains(&path) {
                    return ClientIr::Wrapper(path);
                }
            }
            let name = m.property.name.as_str().to_owned();
            let obj = Box::new(lower_expr_in_class(
                &m.object, imports, bindings, types, class_ctx,
            ));
            ClientIr::Member {
                obj,
                key_repr: Some(format!("lit:{name}")),
                key: Some(name),
                optional: m.optional,
            }
        }
        Expression::ComputedMemberExpression(m) => ClientIr::Member {
            obj: Box::new(lower_expr_in_class(
                &m.object, imports, bindings, types, class_ctx,
            )),
            key: static_member_key(&m.expression),
            key_repr: expr_key_repr(&m.expression, bindings),
            optional: m.optional,
        },
        Expression::PrivateFieldExpression(p) => ClientIr::PrivateField {
            obj: Box::new(lower_expr_in_class(
                &p.object, imports, bindings, types, class_ctx,
            )),
            name: format!("#{}", p.field.name.as_str()),
            optional: p.optional,
        },
        Expression::ObjectExpression(obj) => {
            lower_inline_obj(obj, imports, bindings, types, class_ctx)
        }
        Expression::LogicalExpression(log) => match log.operator {
            LogicalOperator::Coalesce | LogicalOperator::Or => ClientIr::Coalesce(
                Box::new(lower_expr_in_class(
                    &log.left, imports, bindings, types, class_ctx,
                )),
                Box::new(lower_expr_in_class(
                    &log.right, imports, bindings, types, class_ctx,
                )),
            ),
            LogicalOperator::And => ClientIr::And(Box::new(lower_expr_in_class(
                &log.right, imports, bindings, types, class_ctx,
            ))),
        },
        Expression::ConditionalExpression(cond) => ClientIr::Cond(
            Box::new(lower_expr_in_class(
                &cond.consequent,
                imports,
                bindings,
                types,
                class_ctx,
            )),
            Box::new(lower_expr_in_class(
                &cond.alternate,
                imports,
                bindings,
                types,
                class_ctx,
            )),
        ),
        Expression::AssignmentExpression(assign) => {
            lower_assign_expr(assign, imports, bindings, types, class_ctx)
        }
        _ => ClientIr::Other,
    }
}

include!("ir_assign.rs");
include!("ir_lower.rs");
