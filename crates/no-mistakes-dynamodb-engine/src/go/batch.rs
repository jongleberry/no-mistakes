use super::{children, literal, text, DynamoOperationFact, Node, StaticValue};
use crate::facts::{DynamoOpKind, DynamoTransactionTarget};
use std::collections::BTreeMap;

fn body(n: Node<'_>) -> Option<Node<'_>> {
    match n.kind() {
        "literal_value" => Some(n),
        "composite_literal" => n.child_by_field_name("body"),
        "literal_element" | "unary_expression" => body(n.named_child(0)?),
        _ => None,
    }
}

pub(super) fn get<'a>(n: Node<'a>, key: &str, s: &str) -> Option<Node<'a>> {
    children(n)
        .filter_map(|f| pair(f, s))
        .find(|p| p.0 == key)
        .map(|p| p.1)
}

fn entries<'a, 's>(n: Node<'a>, s: &'s str) -> Option<Vec<(&'s str, Node<'a>)>> {
    children(body(n)?)
        .map(|f| {
            Some((
                literal(f.named_child(0)?.named_child(0)?, s)?,
                pair(f, s)?.1,
            ))
        })
        .collect()
}

fn size(op: &mut DynamoOperationFact, n: Node<'_>, s: &str) -> Option<usize> {
    entries(n, s)?
        .into_iter()
        .map(|(table, v)| {
            op.possible_tables.insert(table.to_owned());
            let list = if op.operation == DynamoOpKind::BatchGetItem {
                get(body(v)?, "Keys", s)?
            } else {
                v
            };
            Some(children(body(list)?).count())
        })
        .sum()
}

fn binary(value: Node<'_>, s: &str) -> Option<Vec<u8>> {
    let ty = value.child_by_field_name("type")?;
    if text(ty, s) != "[]byte" {
        return None;
    }
    if let Some(operand) = value.child_by_field_name("operand") {
        return Some(literal(operand, s)?.as_bytes().to_vec());
    }
    children(body(value)?)
        .map(|n| text(n, s).parse().ok())
        .collect()
}

fn attribute(v: Node<'_>, s: &str, typed: bool) -> Option<String> {
    let ty = v.named_child(0)?.child_by_field_name("type")?;
    let kind = text(ty, s).rsplit_once(".AttributeValueMember")?.1;
    let value = get(body(v)?, "Value", s)?;
    if !typed {
        return (kind == "S")
            .then(|| literal(value, s).map(str::to_owned))
            .flatten();
    }
    match kind {
        "S" | "N" => Some(format!("{kind}:{}", literal(value, s)?)),
        "BOOL" if matches!(value.kind(), "true" | "false") => {
            Some(format!("BOOL:{}", text(value, s)))
        }
        "B" => Some(format!("B:{:?}", binary(value, s)?)),
        _ => None,
    }
}

fn attributes(n: Node<'_>, s: &str, typed: bool) -> Option<(BTreeMap<String, String>, bool)> {
    let fields = entries(n, s)?;
    let count = fields.len();
    let map: BTreeMap<_, _> = fields
        .into_iter()
        .filter_map(|(k, v)| Some((k.to_owned(), attribute(v, s, typed)?)))
        .collect();
    let complete = map.len() == count && count > 0;
    Some((map, complete))
}

fn target(n: Node<'_>, s: &str, aws: Option<&str>) -> Option<DynamoTransactionTarget> {
    let (action, v) = pair(children(body(n)?).next()?, s)?;
    let fields = body(v)?;
    let mut item = DynamoOperationFact::default();
    super::apply(&mut item, "TableName", get(fields, "TableName", s)?, s, aws);
    let is_item = action == "Put";
    let (attrs, complete) = get(fields, if is_item { "Item" } else { "Key" }, s)
        .and_then(|v| attributes(v, s, true))
        .unwrap_or_default();
    Some(DynamoTransactionTarget {
        table: item.table,
        key_fingerprint: complete
            .then(|| serde_json::to_string(&attrs).ok())
            .flatten()
            .map(StaticValue::Known)
            .unwrap_or_default(),
        line: n.start_position().row + 1,
        attributes: attrs,
        is_item,
    })
}

pub(super) fn apply(
    op: &mut DynamoOperationFact,
    key: &str,
    v: Node<'_>,
    s: &str,
    aws: Option<&str>,
) {
    match key {
        "RequestItems" => {
            op.batch_size = size(op, v, s).map(StaticValue::Known).unwrap_or_default();
        }
        "TransactItems" => {
            if let Some(items) = body(v) {
                op.batch_size = StaticValue::Known(children(items).count());
                op.transaction_targets =
                    children(items).filter_map(|n| target(n, s, aws)).collect();
            }
        }
        _ => {
            if let Some(fields) = entries(v, s) {
                op.written_attributes =
                    StaticValue::Known(fields.into_iter().map(|p| p.0.to_owned()).collect());
                op.written_string_attributes = attributes(v, s, false).unwrap_or_default().0;
            }
        }
    }
}

pub(super) fn pair<'a, 's>(field: Node<'a>, source: &'s str) -> Option<(&'s str, Node<'a>)> {
    if field.kind() != "keyed_element" {
        return None;
    }
    Some((
        text(field.named_child(0)?, source),
        field.named_child(1)?.named_child(0)?,
    ))
}
