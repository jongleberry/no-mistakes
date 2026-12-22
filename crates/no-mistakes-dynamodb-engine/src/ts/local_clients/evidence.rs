use super::ir::{lower_expr, ClientIr};
use super::types::{TypeHint, TypeIndex};
use super::{is_global_id, unwrap_keep_non_null};
use crate::ts::imports::{map_command_symbol, TsDynamoImports};
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, ArrowFunctionExpression, CallExpression, ChainElement, Class,
    Expression, Function, FunctionBody, ObjectMethodProperty, ReturnStatement, TSType,
};
use oxc_ast_visit::Visit;
use oxc_syntax::scope::ScopeFlags;
use rustc_hash::FxHashMap;

#[derive(Clone, Debug)]
pub(super) enum EntriesIr {
    Expr(ClientIr),
    ObjectEntries(ClientIr),
    MapEntries(u32),
    ArrayValues(Vec<ClientIr>),
    CallbackValues(Vec<ClientIr>),
    TypeHint(TypeHint),
}

#[derive(Clone, Debug)]
pub(super) enum ClientUseTarget {
    Map(u32),
    Binding(u32),
    Call {
        callee: u32,
        args: Vec<ClientUseTarget>,
    },
    None,
}

#[derive(Clone, Debug)]
pub(super) struct CallArgUse {
    pub(super) callee: u32,
    pub(super) arg_index: usize,
    pub(super) target: ClientUseTarget,
}

pub(super) fn lower_entries_source(
    expr: &Expression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
) -> Vec<EntriesIr> {
    let mut out = Vec::new();
    let cast = types.expr_cast_entries_hint(expr);
    if !cast.is_empty() {
        out.push(EntriesIr::TypeHint(cast));
    }
    let unwrapped = unwrap_expr_keep_non_null_deep(expr);
    match unwrapped {
        Expression::ArrayExpression(arr) => {
            let mut vals = Vec::new();
            for el in &arr.elements {
                match el {
                    ArrayExpressionElement::SpreadElement(sp) => {
                        out.extend(lower_entries_source(&sp.argument, imports, bindings, types));
                    }
                    other => {
                        if let Some(val) = entry_pair_value_ir(other, imports, bindings, types) {
                            vals.push(val);
                        }
                    }
                }
            }
            if !vals.is_empty() {
                out.push(EntriesIr::ArrayValues(vals));
            }
        }
        Expression::CallExpression(call) => {
            if let Some(entries) = lower_entries_call(call, imports, bindings, types) {
                out.push(entries);
            } else {
                out.push(EntriesIr::Expr(lower_expr(
                    unwrapped, imports, bindings, types,
                )));
            }
        }
        _ => {
            out.push(EntriesIr::Expr(lower_expr(
                unwrapped, imports, bindings, types,
            )));
        }
    }
    out
}

pub(super) fn entry_pair_value_ir(
    el: &ArrayExpressionElement<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
) -> Option<ClientIr> {
    pair_value_expr(el.as_expression()?).map(|val| lower_expr(val, imports, bindings, types))
}

pub(super) fn pair_value_expr<'a>(expr: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    let Expression::ArrayExpression(pair) = unwrap_keep_non_null(expr) else {
        return None;
    };
    if pair.elements.len() != 2
        || matches!(pair.elements[0], ArrayExpressionElement::SpreadElement(_))
    {
        return None;
    }
    pair.elements[1].as_expression()
}

fn lower_entries_call(
    call: &CallExpression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
) -> Option<EntriesIr> {
    let Expression::StaticMemberExpression(m) = unwrap_keep_non_null(&call.callee) else {
        return None;
    };
    let obj = unwrap_keep_non_null(&m.object);
    let prop = m.property.name.as_str();
    if prop == "entries" {
        if matches!(obj, Expression::Identifier(id) if id.name == "Object" && is_global_id(id, bindings))
        {
            let arg = call.arguments.first().and_then(Argument::as_expression)?;
            let hint = types.expr_cast_record_hint(arg);
            if !hint.is_empty() {
                return Some(EntriesIr::TypeHint(hint));
            }
            return Some(EntriesIr::ObjectEntries(lower_expr(
                arg, imports, bindings, types,
            )));
        }
        if let Expression::Identifier(id) = obj {
            let bid = bindings.get(&id.span.start).copied()?;
            return Some(EntriesIr::MapEntries(bid));
        }
    }
    if prop == "map" {
        let cb = call.arguments.first().and_then(Argument::as_expression)?;
        let vals = extract_callback_pair_values(cb, imports, bindings, types);
        if !vals.is_empty() {
            return Some(EntriesIr::CallbackValues(vals));
        }
    }
    if prop == "from"
        && matches!(obj, Expression::Identifier(id) if id.name == "Array" && is_global_id(id, bindings))
    {
        if let Some(cb) = call.arguments.get(1).and_then(Argument::as_expression) {
            let vals = extract_callback_pair_values(cb, imports, bindings, types);
            if !vals.is_empty() {
                return Some(EntriesIr::CallbackValues(vals));
            }
        }
        if let Some(src) = call.arguments.first().and_then(Argument::as_expression) {
            return Some(EntriesIr::Expr(lower_expr(src, imports, bindings, types)));
        }
    }
    None
}

include!("evidence_use.rs");
