use super::batch::{
    extract_batch_get_size, extract_batch_write_size, extract_item_or_key_attrs,
    extract_transact_items,
};
use super::bindings::{Binding, Scope};
use super::conditions;
use super::syntax::{
    bool_literal, dict_string_map, has_kwargs_unpack, int_literal, kwarg, line_number, str_literal,
};
use crate::facts::{
    DynamoLanguage, DynamoOpKind, DynamoOperationFact, DynamoPaginationState, StaticValue,
};
use ruff_python_ast::ExprCall;
use ruff_text_size::Ranged;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LoopState {
    None,
    For,
    While,
}

pub(super) fn op_kind(binding: &Binding, method: &str) -> Option<DynamoOpKind> {
    const CLIENT_OPS: &[(&str, DynamoOpKind)] = &[
        ("scan", DynamoOpKind::Scan),
        ("query", DynamoOpKind::Query),
        ("get_item", DynamoOpKind::GetItem),
        ("put_item", DynamoOpKind::PutItem),
        ("update_item", DynamoOpKind::UpdateItem),
        ("delete_item", DynamoOpKind::DeleteItem),
        ("batch_get_item", DynamoOpKind::BatchGetItem),
        ("batch_write_item", DynamoOpKind::BatchWriteItem),
        ("transact_write_items", DynamoOpKind::TransactWriteItems),
        ("transact_get_items", DynamoOpKind::TransactGetItems),
    ];
    let lookup =
        |table: &[(&str, DynamoOpKind)]| table.iter().find(|&&(m, _)| m == method).map(|&(_, k)| k);
    match binding {
        Binding::Client => lookup(CLIENT_OPS),
        Binding::Resource => lookup(&CLIENT_OPS[6..8]),
        Binding::Table(_) => lookup(&CLIENT_OPS[..6]),
        _ => None,
    }
}

pub(super) fn build_operation(
    file: &str,
    source: &str,
    call: &ExprCall,
    kind: DynamoOpKind,
    bound_table: Option<StaticValue<String>>,
    scope: &Scope,
    loop_state: LoopState,
) -> Option<DynamoOperationFact> {
    if has_kwargs_unpack(call) {
        return None;
    }
    let line = line_number(source, call.range().start().to_u32());
    let mut op = DynamoOperationFact::new(DynamoLanguage::Python, file.to_owned(), line, kind);
    op.in_loop = loop_state != LoopState::None;
    op.loop_iteration_uncertain = loop_state == LoopState::While;
    op.pagination = match kind {
        DynamoOpKind::Scan | DynamoOpKind::Query => DynamoPaginationState::Unknown,
        _ => DynamoPaginationState::NotApplicable,
    };
    op.table = kwarg(call, "TableName")
        .map(|expr| str_literal(expr).map_or(StaticValue::Unknown, StaticValue::Known))
        .or(bound_table)
        .unwrap_or_default();
    apply_read_options(&mut op, call, scope);
    apply_write_options(&mut op, call, kind, source);
    Some(op)
}

fn apply_read_options(op: &mut DynamoOperationFact, call: &ExprCall, scope: &Scope) {
    if let Some(index) = kwarg(call, "IndexName") {
        op.index_name_specified = true;
        op.index_name = str_literal(index).map_or(StaticValue::Unknown, StaticValue::Known);
        op.index_name_uncertain = op.index_name.known().is_none();
    }
    if let Some(consistent) = kwarg(call, "ConsistentRead") {
        op.consistent_read =
            bool_literal(consistent).map_or(StaticValue::Unknown, StaticValue::Known);
        op.consistent_read_uncertain = op.consistent_read.known().is_none();
    }
    if let Some(names) = kwarg(call, "ExpressionAttributeNames") {
        match dict_string_map(names) {
            Some((map, uncertain)) => {
                op.expression_attribute_names = map;
                op.expression_attribute_names_uncertain = uncertain;
            }
            None => op.expression_attribute_names_uncertain = true,
        }
    }
    if let Some(kce) = kwarg(call, "KeyConditionExpression") {
        op.key_condition_expression =
            conditions::key_condition_expr(kce, scope, &mut op.expression_attribute_names);
    }
    if let Some(filter) = kwarg(call, "FilterExpression") {
        if let Some(text) = str_literal(filter) {
            op.filter_expression = StaticValue::Known(text);
        } else {
            op.filter_expression = StaticValue::Unknown;
            op.filter_expression_present = conditions::is_filter_present(filter, scope);
        }
    }
    if let Some(limit) = kwarg(call, "Limit").and_then(int_literal) {
        op.limit = StaticValue::Known(limit);
    }
}

fn apply_write_options(
    op: &mut DynamoOperationFact,
    call: &ExprCall,
    kind: DynamoOpKind,
    source: &str,
) {
    match kind {
        DynamoOpKind::PutItem => {
            if let Some(item) = kwarg(call, "Item") {
                extract_item_or_key_attrs(item, op);
            }
        }
        DynamoOpKind::GetItem | DynamoOpKind::UpdateItem | DynamoOpKind::DeleteItem => {
            if let Some(key) = kwarg(call, "Key") {
                extract_item_or_key_attrs(key, op);
            }
        }
        DynamoOpKind::BatchGetItem => {
            if let Some(req) = kwarg(call, "RequestItems") {
                op.batch_size = extract_batch_get_size(req);
            }
        }
        DynamoOpKind::BatchWriteItem => {
            if let Some(req) = kwarg(call, "RequestItems") {
                op.batch_size = extract_batch_write_size(req);
            }
        }
        DynamoOpKind::TransactWriteItems | DynamoOpKind::TransactGetItems => {
            if let Some(items) = kwarg(call, "TransactItems") {
                let (size, targets) = extract_transact_items(items, source);
                op.batch_size = size;
                op.transaction_targets = targets;
            }
        }
        _ => {}
    }
}
