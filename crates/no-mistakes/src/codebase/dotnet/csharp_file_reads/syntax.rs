use super::eval::eval_path_template;
use super::{clean_ident, DelegateArg, HelperDelegate, PathTemplate};
use std::collections::BTreeMap;
use tree_sitter::Node;

pub(super) fn is_sink_call(node: Node<'_>, source: &str) -> bool {
    match node.kind() {
        "invocation_expression" => node
            .child_by_field_name("function")
            .and_then(|func| split_call_target(func, source))
            .is_some_and(|(receiver, name)| is_file_sink(receiver.as_deref(), &name)),
        "object_creation_expression" => node.child_by_field_name("type").is_some_and(|t| {
            matches!(
                &source[t.byte_range()],
                "StreamReader" | "System.IO.StreamReader"
            )
        }),
        _ => false,
    }
}

fn is_file_sink(receiver: Option<&str>, name: &str) -> bool {
    matches!(
        (receiver, name),
        (
            Some("File" | "System.IO.File"),
            "ReadAllText"
                | "ReadAllTextAsync"
                | "ReadAllLines"
                | "ReadAllLinesAsync"
                | "ReadLines"
                | "ReadLinesAsync"
                | "ReadAllBytes"
                | "ReadAllBytesAsync"
                | "OpenRead"
                | "OpenText"
        ) | (
            Some("XDocument" | "System.Xml.Linq.XDocument" | "XElement" | "XmlDocument"),
            "Load"
        )
    )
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

pub(super) fn call_arg_nodes<'a>(node: Node<'a>) -> Vec<Node<'a>> {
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
            if matches!(arg.kind(), "argument" | "attribute_argument") {
                arg.named_child(arg.named_child_count().saturating_sub(1) as u32)
            } else {
                Some(arg)
            }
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

pub(super) fn return_expression<'a>(method: Node<'a>) -> Option<Node<'a>> {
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

pub(super) fn inline_data_rows(method: Node<'_>, source: &str) -> Vec<Vec<String>> {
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
            let row: Vec<String> = call_arg_nodes(attr)
                .into_iter()
                .filter_map(|arg| unquote_csharp_string(arg, source))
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
            eval_path_template(arg, source, bindings)
                .map(DelegateArg::Template)
                .or_else(|| {
                    parse_delegate(arg, source, bindings).map(|c| DelegateArg::Call(Box::new(c)))
                })
        })
        .collect();
    Some(HelperDelegate {
        receiver,
        name,
        args,
    })
}
