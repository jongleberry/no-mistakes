use super::eval::eval_path_template;
use super::{clean_ident, DelegateArg, HelperDelegate, PathTemplate};
use std::collections::BTreeMap;
use tree_sitter::Node;

pub(super) fn arg_name<'a>(expr: Node<'_>, source: &'a str) -> Option<&'a str> {
    let arg = expr.parent()?;
    let name = arg.child_by_field_name("name")?;
    Some(source[name.byte_range()].trim_start_matches('@'))
}

pub(super) fn split_call_target(func: Node<'_>, source: &str) -> Option<(Option<String>, String)> {
    match func.kind() {
        "identifier" => Some((None, clean_ident(func, source))),
        "member_access_expression" => {
            let name = clean_ident(func.child_by_field_name("name")?, source);
            let expr = func.child_by_field_name("expression")?;
            Some((Some(source[expr.byte_range()].trim().to_string()), name))
        }
        _ => None,
    }
}

pub(super) fn call_arg_nodes(node: Node<'_>) -> Vec<Node<'_>> {
    let list = node.child_by_field_name("arguments").or_else(|| {
        let mut c = node.walk();
        let found = node
            .named_children(&mut c)
            .find(|n| matches!(n.kind(), "argument_list" | "attribute_argument_list"));
        found
    });
    let Some(list) = list else {
        return Vec::new();
    };
    let mut cursor = list.walk();
    list.named_children(&mut cursor)
        .filter_map(|arg| {
            if !matches!(arg.kind(), "argument" | "attribute_argument") {
                return None;
            }
            // Attribute properties (TestName = ..., DisplayName = ...) are metadata.
            if arg.kind() == "attribute_argument"
                && arg
                    .child_by_field_name("name")
                    .and_then(|name| name.next_sibling())
                    .is_some_and(|op| op.kind() == "=")
            {
                return None;
            }
            let mut children = arg.walk();
            arg.named_children(&mut children)
                .filter(|n| !n.is_extra())
                .last()
        })
        .collect()
}

pub(super) fn unquote_csharp_string(node: Node<'_>, source: &str) -> Option<String> {
    let raw = &source[node.byte_range()];
    match node.kind() {
        "string_literal" => Some(
            raw.strip_prefix('"')?
                .strip_suffix('"')?
                .replace("\\\\", "\\")
                .replace("\\\"", "\""),
        ),
        "verbatim_string_literal" => Some(
            raw.strip_prefix("@\"")?
                .strip_suffix('"')?
                .replace("\"\"", "\""),
        ),
        "raw_string_literal" => {
            let quotes = raw.bytes().take_while(|&b| b == b'"').count();
            (quotes >= 3 && raw.len() >= quotes * 2)
                .then(|| raw[quotes..raw.len() - quotes].trim().to_string())
        }
        _ => None,
    }
}

pub(super) fn return_expression(method: Node<'_>) -> Option<Node<'_>> {
    if let Some(expr) = method.child_by_field_name("body") {
        if expr.kind() == "arrow_expression_clause" {
            return expr.named_child(0);
        }
        if expr.kind() != "block" {
            return Some(expr);
        }
    }
    let mut stack = vec![method];
    while let Some(node) = stack.pop() {
        if node.kind() == "arrow_expression_clause" || node.kind() == "return_statement" {
            return node.named_child(0);
        }
        let mut c = node.walk();
        for child in node.named_children(&mut c) {
            stack.push(child);
        }
    }
    None
}

pub(super) fn collect_method_calls<'a>(node: Node<'a>, out: &mut Vec<Node<'a>>) {
    if matches!(
        node.kind(),
        "invocation_expression" | "object_creation_expression"
    ) {
        out.push(node);
    }
    let mut c = node.walk();
    for child in node.named_children(&mut c) {
        collect_method_calls(child, out);
    }
}

pub(super) fn inline_data_rows(method: Node<'_>, source: &str) -> Vec<Vec<Option<PathTemplate>>> {
    let mut rows = Vec::new();
    let mut c = method.walk();
    for child in method.named_children(&mut c) {
        if child.kind() != "attribute_list" {
            continue;
        }
        let mut ac = child.walk();
        for attr in child.named_children(&mut ac) {
            if attr.kind() != "attribute" {
                continue;
            }
            let Some(name) = attr.child_by_field_name("name") else {
                continue;
            };
            if !matches!(
                &source[name.byte_range()],
                "InlineData" | "TestCase" | "DataRow"
            ) {
                continue;
            }
            let row: Vec<_> = call_arg_nodes(attr)
                .into_iter()
                .map(|arg| eval_path_template(arg, source, &BTreeMap::new()))
                .collect();
            if !row.is_empty() {
                rows.push(row);
            }
        }
    }
    rows
}

pub(super) fn parse_delegate(
    node: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, PathTemplate>,
) -> Option<HelperDelegate> {
    if node.kind() != "invocation_expression" {
        return None;
    }
    let (receiver, name) = split_call_target(node.child_by_field_name("function")?, source)?;
    let args = call_arg_nodes(node)
        .into_iter()
        .map(|arg| {
            let value = eval_path_template(arg, source, bindings)
                .map(DelegateArg::Template)
                .or_else(|| {
                    parse_delegate(arg, source, bindings).map(|c| DelegateArg::Call(Box::new(c)))
                });
            (arg_name(arg, source).map(str::to_owned), value)
        })
        .collect();
    Some(HelperDelegate {
        receiver,
        name,
        args,
    })
}
