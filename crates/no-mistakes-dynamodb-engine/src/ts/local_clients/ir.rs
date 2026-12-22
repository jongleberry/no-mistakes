use super::{is_sdk_client_class, static_member_key, unwrap_keep_non_null};
use crate::ts::imports::TsDynamoImports;
use crate::ts::literals::prop_key_name;
use crate::ts::member_callee_path;
use oxc_ast::ast::{ChainElement, Expression, ObjectExpression, ObjectPropertyKind};
use oxc_syntax::operator::LogicalOperator;
use rustc_hash::FxHashMap;

pub(super) use super::mentions::{collect_expr_mentions, collect_stmt_mentions, MentionSet};

#[derive(Clone, Debug)]
pub(super) enum ClientIr {
    SdkClient,
    MaybeSdkClient,
    Wrapper(String),
    Ident(u32),
    NonNull(Box<Self>),
    Await(Box<Self>, MentionSet),
    CallIdent {
        callee: u32,
        optional: bool,
    },
    MapGet {
        map: u32,
    },
    Member {
        obj: Box<Self>,
        key: Option<String>,
        optional: bool,
    },
    InlineObj(Vec<(Option<String>, Self)>),
    Coalesce(Box<Self>, Box<Self>),
    Cond(Box<Self>, Box<Self>),
    And(Box<Self>),
    Other,
}

pub(super) fn lower_expr(
    expr: &Expression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
) -> ClientIr {
    let expr = unwrap_keep_non_null(expr);
    match expr {
        Expression::TSNonNullExpression(n) => {
            ClientIr::NonNull(Box::new(lower_expr(&n.expression, imports, bindings)))
        }
        Expression::ChainExpression(c) => lower_chain(&c.expression, false, imports, bindings),
        Expression::AwaitExpression(a) => ClientIr::Await(
            Box::new(lower_expr(&a.argument, imports, bindings)),
            collect_expr_mentions(&a.argument, imports, bindings),
        ),
        Expression::NewExpression(_) => {
            if super::is_direct_client_init(expr, imports, bindings) {
                ClientIr::SdkClient
            } else {
                ClientIr::Other
            }
        }
        Expression::CallExpression(call) => lower_call(call, call.optional, imports, bindings),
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
                obj: Box::new(lower_expr(&m.object, imports, bindings)),
                key: Some(m.property.name.as_str().to_owned()),
                optional: m.optional,
            }
        }
        Expression::ComputedMemberExpression(m) => ClientIr::Member {
            obj: Box::new(lower_expr(&m.object, imports, bindings)),
            key: static_member_key(&m.expression),
            optional: m.optional,
        },
        Expression::ObjectExpression(obj) => lower_inline_obj(obj, imports, bindings),
        Expression::LogicalExpression(log) => match log.operator {
            LogicalOperator::Coalesce | LogicalOperator::Or => ClientIr::Coalesce(
                Box::new(lower_expr(&log.left, imports, bindings)),
                Box::new(lower_expr(&log.right, imports, bindings)),
            ),
            LogicalOperator::And => {
                ClientIr::And(Box::new(lower_expr(&log.right, imports, bindings)))
            }
        },
        Expression::ConditionalExpression(cond) => ClientIr::Cond(
            Box::new(lower_expr(&cond.consequent, imports, bindings)),
            Box::new(lower_expr(&cond.alternate, imports, bindings)),
        ),
        _ => ClientIr::Other,
    }
}

fn lower_chain(
    chain: &ChainElement<'_>,
    opt: bool,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
) -> ClientIr {
    match chain {
        ChainElement::TSNonNullExpression(n) => {
            ClientIr::NonNull(Box::new(lower_expr(&n.expression, imports, bindings)))
        }
        ChainElement::CallExpression(call) => {
            lower_call(call, opt || call.optional, imports, bindings)
        }
        ChainElement::StaticMemberExpression(m) => ClientIr::Member {
            obj: Box::new(lower_expr(&m.object, imports, bindings)),
            key: Some(m.property.name.as_str().to_owned()),
            optional: opt || m.optional,
        },
        ChainElement::ComputedMemberExpression(m) => ClientIr::Member {
            obj: Box::new(lower_expr(&m.object, imports, bindings)),
            key: static_member_key(&m.expression),
            optional: opt || m.optional,
        },
        ChainElement::PrivateFieldExpression(_) => ClientIr::Other,
    }
}

fn lower_call(
    call: &oxc_ast::ast::CallExpression<'_>,
    optional: bool,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
) -> ClientIr {
    let callee = unwrap_keep_non_null(&call.callee);
    if let Expression::StaticMemberExpression(m) = callee {
        if m.property.name == "from" && is_sdk_client_class(&m.object, imports, bindings) {
            return if optional || m.optional {
                ClientIr::MaybeSdkClient
            } else {
                ClientIr::SdkClient
            };
        }
        if m.property.name == "get" {
            if let Expression::Identifier(pool) = unwrap_keep_non_null(&m.object) {
                if let Some(&map) = bindings.get(&pool.span.start) {
                    return ClientIr::MapGet { map };
                }
            }
        }
    }
    if let Expression::Identifier(id) = callee {
        if let Some(&callee) = bindings.get(&id.span.start) {
            return ClientIr::CallIdent { callee, optional };
        }
    }
    ClientIr::Other
}

fn lower_inline_obj(
    obj: &ObjectExpression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
) -> ClientIr {
    let mut entries = Vec::new();
    for prop in &obj.properties {
        match prop {
            ObjectPropertyKind::ObjectProperty(p) => {
                entries.push((
                    prop_key_name(&p.key),
                    lower_expr(&p.value, imports, bindings),
                ));
            }
            ObjectPropertyKind::SpreadProperty(_) => entries.push((None, ClientIr::Other)),
            ObjectPropertyKind::MethodProperty(_) => {}
        }
    }
    ClientIr::InlineObj(entries)
}
