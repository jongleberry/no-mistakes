use super::{children, syntax::child_kind, text};
use tree_sitter::Node;

pub(super) fn callee(node: Node<'_>, source: &str) -> Option<String> {
    let field = |name| node.child_by_field_name(name);
    let kind = node.kind();
    if kind == "call"
        && field("arguments").is_none()
        && field("block").is_none()
        && node
            .parent()
            .and_then(|parent| parent.child_by_field_name("receiver"))
            == Some(node)
    {
        return None;
    }
    if !matches!(
        kind,
        "call_expression"
            | "function_call_expression"
            | "invocation_expression"
            | "method_invocation"
            | "member_call_expression"
            | "nullsafe_member_call_expression"
            | "scoped_call_expression"
            | "call"
    ) {
        return None;
    }
    Some(call_name(node, source).unwrap_or_else(|| "<expr>".to_owned()))
}

fn call_name(node: Node<'_>, source: &str) -> Option<String> {
    let field = |name| node.child_by_field_name(name);
    match node.kind() {
        "call_expression" | "function_call_expression" | "invocation_expression" => {
            chain(field("function").or_else(|| node.named_child(0))?, source)
        }
        "method_invocation" => Some(qualified(
            field("object"),
            chain(field("name")?, source)?,
            ".",
            source,
        )),
        "member_call_expression" | "nullsafe_member_call_expression" => Some(qualified(
            field("object"),
            chain(field("name")?, source)?,
            "->",
            source,
        )),
        "scoped_call_expression" => Some(qualified(
            field("scope"),
            chain(field("name")?, source)?,
            "::",
            source,
        )),
        "call" => Some(qualified(
            field("receiver"),
            chain(field("method")?, source)?,
            ".",
            source,
        )),
        _ => None,
    }
}

pub(super) fn is_callee_name(node: Node<'_>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    let field = |name| parent.child_by_field_name(name) == Some(node);
    match parent.kind() {
        "call" => field("method") || field("target"),
        "method_invocation"
        | "member_call_expression"
        | "nullsafe_member_call_expression"
        | "scoped_call_expression" => field("name"),
        "call_expression" | "function_call_expression" | "invocation_expression" => {
            parent
                .child_by_field_name("function")
                .or_else(|| parent.named_child(0))
                == Some(node)
        }
        "selector_expression" | "field_access" => field("field"),
        "member_access_expression" | "scope_resolution" => field("name"),
        "member_expression" | "null_aware_member_expression" => field("property"),
        "navigation_suffix" | "navigation_expression" => {
            field("suffix") || parent.named_child(1) == Some(node)
        }
        "dot" => field("right"),
        _ => false,
    }
}

pub(super) fn chain(node: Node<'_>, source: &str) -> Option<String> {
    let field = |name| node.child_by_field_name(name);
    let pair = |left: Option<Node<'_>>, right: Option<Node<'_>>, separator: &str| {
        Some(format!(
            "{}{separator}{}",
            chain(left?, source)?,
            chain(right?, source)?
        ))
    };
    match node.kind() {
        "identifier" | "field_identifier" | "simple_identifier" | "type_identifier"
        | "constant" | "name" | "alias" | "variable_name" | "qualified_name" | "namespace_name"
        | "relative_scope" | "this" | "self" => {
            Some(text(node, source).trim_start_matches('\\').to_owned())
        }
        "selector_expression" => pair(field("operand"), field("field"), "."),
        "field_access" => pair(field("object"), field("field"), "."),
        "member_expression" | "null_aware_member_expression" => {
            pair(field("object"), field("property"), ".")
        }
        "member_access_expression" => pair(field("expression"), field("name"), "."),
        "navigation_expression" => pair(
            field("target").or_else(|| node.named_child(0)),
            field("suffix").or_else(|| node.named_child(1)),
            ".",
        ),
        "navigation_suffix" | "generic_name" => {
            chain(field("suffix").or_else(|| node.named_child(0))?, source)
        }
        "scope_resolution" => pair(field("scope"), field("name"), "::"),
        "dot" => pair(field("left"), field("right"), "."),
        "call" => call_chain(node, source),
        "generic_type" => chain(children(node).next()?, source),
        _ => None,
    }
}

fn call_chain(node: Node<'_>, source: &str) -> Option<String> {
    if child_kind(node, "arguments").is_some()
        || node.child_by_field_name("arguments").is_some()
        || node.child_by_field_name("block").is_some()
        || child_kind(node, "do_block").is_some()
    {
        return None;
    }
    if let Some(target) = node.child_by_field_name("target") {
        return chain(target, source);
    }
    let receiver = chain(node.child_by_field_name("receiver")?, source)?;
    let method = chain(node.child_by_field_name("method")?, source)?;
    Some(format!("{receiver}.{method}"))
}

fn qualified(receiver: Option<Node<'_>>, name: String, separator: &str, source: &str) -> String {
    match receiver {
        Some(receiver) => {
            let receiver = chain(receiver, source);
            format!(
                "{}{separator}{name}",
                receiver.as_deref().unwrap_or("<expr>")
            )
        }
        None => name,
    }
}
