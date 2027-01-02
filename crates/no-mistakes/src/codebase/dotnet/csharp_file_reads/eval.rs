use super::anchors::{is_anchor_array, is_root_anchor, is_temp_path};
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
            "string_content" | "interpolated_string_text" => {
                joined.push_str(&source[child.byte_range()]);
            }
            "interpolation" => {
                let expr = child.child_by_field_name("expression").or_else(|| {
                    let mut ic = child.walk();
                    let found = child.named_children(&mut ic).find(|n| {
                        !matches!(
                            n.kind(),
                            "interpolation_brace"
                                | "interpolation_alignment_clause"
                                | "interpolation_format_clause"
                        )
                    });
                    found
                })?;
                let value = eval_path_template(expr, source, bindings)?;
                for lit in value.as_literals()? {
                    joined.push_str(&lit);
                }
            }
            _ => {}
        }
    }
    (!joined.is_empty()).then(|| PathTemplate::from_literals(vec![joined]))
}

fn eval_concat(
    node: Node<'_>,
    source: &str,
    bindings: &BTreeMap<String, PathTemplate>,
) -> Option<PathTemplate> {
    if node.child_by_field_name("operator")?.kind() != "+" {
        return None;
    }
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
        let mut args = call_arg_nodes(node);
        // Named path1, path2, ... can appear out of declaration order.
        args.sort_by_key(|arg| super::syntax::arg_name(*arg, source));
        return eval_combine_args(&args, source, bindings);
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
