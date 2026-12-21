//! Narrow Python syntax helpers shared by native DynamoDB and queue checks.
use ruff_python_ast::{Expr, ExprCall, ModModule, Number};
use ruff_python_parser::parse_module;
use std::collections::BTreeMap;

pub const DYNAMO_METHODS: &[&str] = &[
    "scan",
    "query",
    "get_item",
    "put_item",
    "update_item",
    "delete_item",
    "batch_get_item",
    "batch_write_item",
    "transact_write_items",
    "transact_get_items",
];

const DYNAMO_KWARGS: &[&str] = &[
    "TableName",
    "KeyConditionExpression",
    "RequestItems",
    "TransactItems",
    "ConsistentRead",
    "IndexName",
    "FilterExpression",
    "ExpressionAttributeNames",
    "ExclusiveStartKey",
];

pub fn parse(source: &str) -> Option<ModModule> {
    parse_module(source)
        .ok()
        .map(ruff_python_parser::Parsed::into_syntax)
}

pub fn line_number(source: &str, offset: u32) -> usize {
    let end = (offset as usize).min(source.len());
    source.as_bytes()[..end]
        .iter()
        .filter(|&&b| b == b'\n')
        .count()
        + 1
}

pub fn str_literal(expr: &Expr) -> Option<String> {
    match expr {
        Expr::StringLiteral(literal) => Some(literal.value.to_str().to_owned()),
        _ => None,
    }
}

pub fn int_literal(expr: &Expr) -> Option<u64> {
    match expr {
        Expr::NumberLiteral(number) => match &number.value {
            Number::Int(value) => value.as_u64(),
            _ => None,
        },
        _ => None,
    }
}

pub fn bool_literal(expr: &Expr) -> Option<bool> {
    match expr {
        Expr::BooleanLiteral(literal) => Some(literal.value),
        _ => None,
    }
}

pub fn kwarg<'a>(call: &'a ExprCall, name: &str) -> Option<&'a Expr> {
    call.arguments
        .keywords
        .iter()
        .find(|kw| kw.arg.as_ref().is_some_and(|id| id.as_str() == name))
        .map(|kw| &kw.value)
}

pub fn pos_or_kwarg<'a>(call: &'a ExprCall, index: usize, name: &str) -> Option<&'a Expr> {
    call.arguments.args.get(index).or_else(|| kwarg(call, name))
}

pub fn has_kwargs_unpack(call: &ExprCall) -> bool {
    call.arguments.keywords.iter().any(|kw| kw.arg.is_none())
}

pub fn is_dynamodb_kwarg(method: &str, call: &ExprCall) -> bool {
    let method_kwarg = match method {
        "get_item" | "update_item" | "delete_item" => Some("Key"),
        "put_item" => Some("Item"),
        _ => None,
    };
    call.arguments.keywords.iter().any(|kw| {
        kw.arg.as_ref().is_some_and(|id| {
            let name = id.as_str();
            DYNAMO_KWARGS.contains(&name) || method_kwarg == Some(name)
        })
    })
}

pub fn dict_string_map(expr: &Expr) -> Option<(BTreeMap<String, String>, bool)> {
    if matches!(expr, Expr::NoneLiteral(_)) {
        return Some((BTreeMap::new(), false));
    }
    let Expr::Dict(dict) = expr else {
        return None;
    };
    let mut map = BTreeMap::new();
    let mut uncertain = false;
    for item in &dict.items {
        let Some(key_expr) = &item.key else {
            map.clear();
            uncertain = true;
            continue;
        };
        match (str_literal(key_expr), str_literal(&item.value)) {
            (Some(k), Some(v)) => {
                map.insert(k, v);
            }
            (Some(k), None) => {
                map.remove(&k);
                uncertain = true;
            }
            (None, _) => {
                map.clear();
                uncertain = true;
            }
        }
    }
    Some((map, uncertain))
}

pub fn attr_string_value(expr: &Expr) -> Option<String> {
    if let Some(s) = str_literal(expr) {
        return Some(s);
    }
    let Expr::Dict(dict) = expr else {
        return None;
    };
    if dict.items.len() != 1 {
        return None;
    }
    let item = &dict.items[0];
    let key = str_literal(item.key.as_ref()?)?;
    (key == "S").then(|| str_literal(&item.value)).flatten()
}

pub fn attr_scalar_fingerprint(expr: &Expr) -> Option<String> {
    match expr {
        Expr::StringLiteral(literal) => Some(format!("S:{}", literal.value.to_str())),
        Expr::NumberLiteral(number) => match &number.value {
            Number::Int(i) => Some(format!("N:{i}")),
            Number::Float(f) => Some(format!("N:{f}")),
            Number::Complex { .. } => None,
        },
        Expr::BooleanLiteral(b) => Some(format!("BOOL:{}", b.value)),
        Expr::Dict(dict) if dict.items.len() == 1 => {
            let item = &dict.items[0];
            let tag = str_literal(item.key.as_ref()?)?;
            match tag.as_str() {
                "S" | "N" => str_literal(&item.value).map(|v| format!("{tag}:{v}")),
                "BOOL" => bool_literal(&item.value).map(|v| format!("BOOL:{v}")),
                _ => None,
            }
        }
        _ => None,
    }
}
