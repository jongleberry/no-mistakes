use super::syntax::{call_arg_nodes, split_call_target, unquote_csharp_string};
use super::{clean_ident, PathTemplate};
use std::collections::BTreeMap;
use tree_sitter::Node;

pub(super) fn eval_path_template(
    node: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, PathTemplate>,
) -> Option<PathTemplate> {
    match node.kind() {
        "string_literal" | "verbatim_string_literal" | "raw_string_literal" => Some(
            PathTemplate::from_literals(vec![unquote_csharp_string(node, source)?]),
        ),
        "interpolated_string_expression" => eval_interpolated(node, source, bindings),
        "identifier" => bindings.get(&clean_ident(node, source)).cloned(),
        "parenthesized_expression" => eval_path_template(node.named_child(0)?, source, bindings),
        "suppress_nullable_warning_expression" | "cast_expression" => eval_path_template(
            node.named_child(node.named_child_count().checked_sub(1)? as u32)?,
            source,
            bindings,
        ),
        "binary_expression" => eval_concat(node, source, bindings),
        "array_creation_expression" | "implicit_array_creation_expression" => {
            let mut c = node.walk();
            let init = node
                .named_children(&mut c)
                .find(|n| n.kind() == "initializer_expression")?;
            eval_children_list(init, source, bindings)
        }
        "collection_expression" => eval_children_list(node, source, bindings),
        "invocation_expression" => eval_invocation_path(node, source, bindings),
        _ => None,
    }
}

fn eval_interpolated(
    node: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, PathTemplate>,
) -> Option<PathTemplate> {
    let mut joined = String::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "string_content" => joined.push_str(&source[child.byte_range()]),
            "interpolation" => {
                let value = eval_path_template(child.named_child(0)?, source, bindings)?;
                joined.push_str(&value.as_literals()?.join("/"));
            }
            _ => {}
        }
    }
    Some(PathTemplate::from_literals(vec![joined]))
}

fn eval_concat(
    node: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, PathTemplate>,
) -> Option<PathTemplate> {
    let mut l =
        eval_path_template(node.child_by_field_name("left")?, source, bindings)?.as_literals()?;
    let r =
        eval_path_template(node.child_by_field_name("right")?, source, bindings)?.as_literals()?;
    let (Some(last), Some(first)) = (l.last_mut(), r.first()) else {
        return None;
    };
    last.push_str(first);
    l.extend(r.into_iter().skip(1));
    Some(PathTemplate::from_literals(l))
}

pub(super) fn eval_children_list(
    node: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, PathTemplate>,
) -> Option<PathTemplate> {
    let mut parts = Vec::new();
    let mut cursor = node.walk();
    for (idx, child) in node.named_children(&mut cursor).enumerate() {
        if idx == 0 && is_root_anchor(child, source) {
            continue;
        }
        parts.extend(eval_path_template(child, source, bindings)?.parts);
    }
    (!parts.is_empty()).then_some(PathTemplate { parts })
}

fn eval_invocation_path(
    node: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, PathTemplate>,
) -> Option<PathTemplate> {
    let func = node.child_by_field_name("function")?;
    let (receiver, name) = split_call_target(func, source)?;
    if matches!(
        (receiver.as_deref(), name.as_str()),
        (
            Some("Path" | "System.IO.Path"),
            "GetTempPath" | "GetTempFileName"
        )
    ) {
        return None;
    }
    if matches!(
        (receiver.as_deref(), name.as_str()),
        (Some("Path" | "System.IO.Path"), "Combine" | "Join")
    ) {
        return eval_combine_args(&call_arg_nodes(node), source, bindings);
    }
    if func.kind() == "member_access_expression" {
        let target = func.child_by_field_name("expression")?;
        if name == "ToArray" {
            return eval_path_template(target, source, bindings);
        }
        if name == "Concat" {
            let mut parts = eval_path_template(target, source, bindings)
                .map(|t| t.parts)
                .or_else(|| is_anchor_array(target, source).then(Vec::new))?;
            for arg in call_arg_nodes(node) {
                parts.extend(eval_path_template(arg, source, bindings)?.parts);
            }
            return (!parts.is_empty()).then_some(PathTemplate { parts });
        }
    }
    None
}

fn eval_combine_args(
    args: &[Node<'_>],
    source: &str,
    bindings: &BTreeMap<String, PathTemplate>,
) -> Option<PathTemplate> {
    let mut parts = Vec::new();
    for (idx, &arg) in args.iter().enumerate() {
        if idx == 0 && is_root_anchor(arg, source) {
            continue;
        }
        if is_temp_path(arg, source) {
            return None;
        }
        parts.extend(eval_path_template(arg, source, bindings)?.parts);
    }
    (!parts.is_empty()).then_some(PathTemplate { parts })
}

pub(super) fn is_temp_path(node: Node<'_>, source: &str) -> bool {
    let text = &source[node.byte_range()];
    text.contains("GetTempPath") || text.contains("GetTempFileName")
}

pub(super) fn is_root_anchor(node: Node<'_>, source: &str) -> bool {
    if is_temp_path(node, source) {
        return false;
    }
    let text = source[node.byte_range()].trim();
    text.ends_with(".FullName")
        || text.ends_with(".BaseDirectory")
        || text.contains("GetCurrentDirectory(")
        || text.contains("GetDirectoryName(")
        || text.contains("GetFullPath(")
        || text == "sourceFile"
}

pub(super) fn eval_arg_literals(
    node: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, PathTemplate>,
) -> Option<Vec<String>> {
    eval_path_template(node, source, bindings)?.as_literals()
}

fn is_anchor_array(node: Node<'_>, source: &str) -> bool {
    if !matches!(
        node.kind(),
        "array_creation_expression"
            | "implicit_array_creation_expression"
            | "collection_expression"
    ) {
        return false;
    }
    let init = if node.kind() == "collection_expression" {
        Some(node)
    } else {
        let mut c = node.walk();
        let found = node
            .named_children(&mut c)
            .find(|n| n.kind() == "initializer_expression");
        found
    };
    let Some(init) = init else { return false };
    let mut c = init.walk();
    let mut items = init.named_children(&mut c);
    let Some(only) = items.next() else {
        return false;
    };
    items.next().is_none() && is_root_anchor(only, source)
}
