use super::helpers::Helpers;
use tree_sitter::Node;

/// Whether an identifier stands for a value, not a label, a member or a
/// declaration of that name.
pub(super) fn is_value_name(name: Node<'_>) -> bool {
    name.kind() == "simple_identifier"
        && name.parent().is_some_and(|parent| {
            !matches!(
                parent.kind(),
                "value_argument_label"
                    | "navigation_suffix"
                    | "prefix_expression"
                    | "pattern"
                    | "parameter"
                    | "lambda_parameter"
                    | "function_declaration"
            )
        })
}

/// Whether a node is a whole argument or list item: in `login.lowercased()` the
/// name is just a part. The `path:` of a target counts only in a helper call
/// (`with_path`).
pub(super) fn is_complete(node: Node<'_>, source: &str, with_path: bool) -> bool {
    let text = |node: Node<'_>| &source[node.byte_range()];
    let is_path = |argument: Node<'_>| {
        let label = argument.child_by_field_name("name").map(text);
        let mut around = std::iter::successors(argument.parent(), |node| node.parent());
        label == Some("path")
            && !around
                .find(|node| node.kind() == "call_expression")
                .and_then(called)
                .is_some_and(|callee| text(callee).ends_with(".package"))
    };
    node.parent().is_some_and(|parent| {
        parent.kind() == "array_literal"
            || (parent.kind() == "value_argument" && (with_path || !is_path(parent)))
    })
}

/// What `call` calls. After an operator the grammar takes everything before the
/// call as its target: `[...] + feature("Login")` is a call of `[...] + feature`.
pub(super) fn called(call: Node<'_>) -> Option<Node<'_>> {
    if call.kind() != "call_expression" {
        return None;
    }
    let mut callee = call.named_child(0)?;
    loop {
        callee = match callee.kind() {
            "additive_expression" => callee.child_by_field_name("rhs")?,
            "ternary_expression" => callee.child_by_field_name("if_false")?,
            _ => return Some(callee),
        };
    }
}

/// Whether an expression has an operator outside of brackets (returns `false` for comparisons, `&&`, `||` and prefix operators).
pub(super) fn is_operation(value: Node<'_>) -> bool {
    match value.kind() {
        "call_expression" => called(value) != value.named_child(0),
        "additive_expression"
        | "as_expression"
        | "infix_expression"
        | "nil_coalescing_expression"
        | "ternary_expression" => true,
        _ => false,
    }
}

/// The name of the helper that `call` calls.
pub(super) fn helper_callee<'t>(
    call: Node<'t>,
    source: &str,
    helpers: &Helpers<'_>,
) -> Option<Node<'t>> {
    called(call).filter(|callee| {
        callee.kind() == "simple_identifier" && helpers.contains(&source[callee.byte_range()])
    })
}
