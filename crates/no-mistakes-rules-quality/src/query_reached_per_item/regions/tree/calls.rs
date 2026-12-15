use super::{syntax::child_kind, text};
use tree_sitter::Node;

pub(super) fn callee(
    node: Node<'_>,
    source: &str,
    go_types: &std::collections::HashSet<&str>,
) -> Option<String> {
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
    // Go parses handlers[item](item) as a generic conversion when the index
    // could name a type. Without type information it may invoke a function.
    if kind == "type_conversion_expression"
        && field("type").is_some_and(|ty| ty.kind() == "generic_type")
    {
        let target = field("type")?.child_by_field_name("type");
        let conversion = target.is_some_and(|name| go_types.contains(text(name, source)));
        return (!conversion).then(|| "<expr>".to_owned());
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
    if field("arguments").is_some_and(|arguments| {
        let mut cursor = arguments.walk();
        let found = arguments
            .named_children(&mut cursor)
            .any(|child| child.kind() == "variadic_placeholder");
        found
    }) {
        return None;
    }
    Some(call_name(node, source).unwrap_or_else(|| "<expr>".to_owned()))
}

fn call_name(node: Node<'_>, source: &str) -> Option<String> {
    let field = |name| node.child_by_field_name(name);
    let (receiver, name, separator) = match node.kind() {
        "call_expression" | "function_call_expression" | "invocation_expression" => {
            return opt_chain(field("function").or_else(|| node.named_child(0)), source);
        }
        "method_invocation" => ("object", "name", "."),
        "member_call_expression" | "nullsafe_member_call_expression" => ("object", "name", "->"),
        "scoped_call_expression" => ("scope", "name", "::"),
        _ => ("receiver", "method", "."),
    };
    let name = opt_chain(field(name), source)?;
    Some(
        match (field(receiver), opt_chain(field(receiver), source)) {
            (_, Some(receiver)) => format!("{receiver}{separator}{name}"),
            (Some(_), None) => format!("<expr>{separator}{name}"),
            (None, None) => name,
        },
    )
}

pub(super) fn is_callee_name(node: Node<'_>) -> bool {
    node.parent().is_some_and(|parent| {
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
    })
}

fn opt_chain(node: Option<Node<'_>>, source: &str) -> Option<String> {
    node.and_then(|node| chain(node, source))
}

fn pair(
    left: Option<Node<'_>>,
    right: Option<Node<'_>>,
    separator: &str,
    source: &str,
) -> Option<String> {
    opt_chain(left, source)
        .zip(opt_chain(right, source))
        .map(|(left, right)| format!("{left}{separator}{right}"))
}

pub(super) fn chain(node: Node<'_>, source: &str) -> Option<String> {
    let field = |name| node.child_by_field_name(name);
    match node.kind() {
        "identifier" | "field_identifier" | "simple_identifier" | "type_identifier"
        | "constant" | "name" | "alias" | "variable_name" | "qualified_name" | "namespace_name"
        | "relative_scope" | "this" | "self" => {
            Some(text(node, source).trim_start_matches('\\').to_owned())
        }
        "selector_expression" => pair(field("operand"), field("field"), ".", source),
        "field_access" => pair(field("object"), field("field"), ".", source),
        "member_expression" | "null_aware_member_expression" => {
            pair(field("object"), field("property"), ".", source)
        }
        "member_access_expression" => pair(field("expression"), field("name"), ".", source),
        "navigation_expression" => pair(
            field("target").or_else(|| node.named_child(0)),
            field("suffix").or_else(|| node.named_child(1)),
            ".",
            source,
        ),
        "navigation_suffix" | "generic_name" => {
            opt_chain(field("suffix").or_else(|| node.named_child(0)), source)
        }
        "scope_resolution" => pair(field("scope"), field("name"), "::", source),
        "dot" => pair(field("left"), field("right"), ".", source),
        "call" => call_chain(node, source),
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
    match node.child_by_field_name("target") {
        Some(target) => chain(target, source),
        None => pair(
            node.child_by_field_name("receiver"),
            node.child_by_field_name("method"),
            ".",
            source,
        ),
    }
}
