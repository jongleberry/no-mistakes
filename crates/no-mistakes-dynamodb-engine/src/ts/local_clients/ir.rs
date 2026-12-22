use super::fn_body::collect_fn_return_exprs;
use super::types::{TypeHint, TypeIndex};
use super::{is_global_id, is_sdk_client_class, static_member_key, unwrap_keep_non_null};
use crate::ts::imports::TsDynamoImports;
use crate::ts::literals::prop_key_name;
use crate::ts::member_callee_path;
use oxc_ast::ast::{
    Argument, ChainElement, Expression, ObjectExpression, ObjectMethodKind, ObjectPropertyKind,
};
use oxc_syntax::operator::LogicalOperator;
use rustc_hash::FxHashMap;

#[derive(Clone, Debug)]
pub(super) enum InlineObjEntry {
    Spread(ClientIr),
    Prop {
        key: Option<String>,
        value: ClientIr,
    },
    Method(Option<String>),
    Getter {
        key: Option<String>,
        returns: Vec<ClientIr>,
    },
}

#[derive(Clone, Debug)]
pub(super) enum ClientIr {
    SdkClient,
    MaybeSdkClient,
    Wrapper(String),
    Ident(u32),
    NonNull(Box<Self>),
    Await(Box<Self>),
    CallIdent {
        callee: u32,
        optional: bool,
        args: Vec<Self>,
    },
    Spread(Box<Self>),
    CastClient(Box<Self>, TypeHint),
    MapGet {
        map: u32,
    },
    Member {
        obj: Box<Self>,
        key: Option<String>,
        optional: bool,
    },
    InlineObj(Vec<InlineObjEntry>),
    Coalesce(Box<Self>, Box<Self>),
    Cond(Box<Self>, Box<Self>),
    And(Box<Self>),
    Absence,
    Other,
}

pub(super) fn lower_expr(
    expr: &Expression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
) -> ClientIr {
    if super::is_absence_literal(expr, bindings) {
        return ClientIr::Absence;
    }
    let cast = types.expr_cast_client_hint(expr);
    let inner = lower_expr_inner(unwrap_keep_non_null(expr), imports, bindings, types);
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
) -> ClientIr {
    match expr {
        Expression::TSNonNullExpression(n) => ClientIr::NonNull(Box::new(lower_expr(
            &n.expression,
            imports,
            bindings,
            types,
        ))),
        Expression::ChainExpression(c) => {
            lower_chain(&c.expression, false, imports, bindings, types)
        }
        Expression::AwaitExpression(a) => {
            ClientIr::Await(Box::new(lower_expr(&a.argument, imports, bindings, types)))
        }
        Expression::SequenceExpression(seq) => {
            seq.expressions.last().map_or(ClientIr::Other, |last| {
                lower_expr(last, imports, bindings, types)
            })
        }
        Expression::NewExpression(_) => {
            if super::is_direct_client_init(expr, imports, bindings) {
                ClientIr::SdkClient
            } else {
                ClientIr::Other
            }
        }
        Expression::CallExpression(call) => {
            lower_call(call, call.optional, imports, bindings, types)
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
            ClientIr::Member {
                obj: Box::new(lower_expr(&m.object, imports, bindings, types)),
                key: Some(m.property.name.as_str().to_owned()),
                optional: m.optional,
            }
        }
        Expression::ComputedMemberExpression(m) => ClientIr::Member {
            obj: Box::new(lower_expr(&m.object, imports, bindings, types)),
            key: static_member_key(&m.expression),
            optional: m.optional,
        },
        Expression::ObjectExpression(obj) => lower_inline_obj(obj, imports, bindings, types),
        Expression::LogicalExpression(log) => match log.operator {
            LogicalOperator::Coalesce | LogicalOperator::Or => ClientIr::Coalesce(
                Box::new(lower_expr(&log.left, imports, bindings, types)),
                Box::new(lower_expr(&log.right, imports, bindings, types)),
            ),
            LogicalOperator::And => {
                ClientIr::And(Box::new(lower_expr(&log.right, imports, bindings, types)))
            }
        },
        Expression::ConditionalExpression(cond) => ClientIr::Cond(
            Box::new(lower_expr(&cond.consequent, imports, bindings, types)),
            Box::new(lower_expr(&cond.alternate, imports, bindings, types)),
        ),
        _ => ClientIr::Other,
    }
}

include!("ir_lower.rs");
