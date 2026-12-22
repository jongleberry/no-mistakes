use super::{
    response::{leftovers, mentions},
    retry::compact,
    syntax::{children, text},
};
use crate::native_retry::Path;
use tree_sitter::Node;
pub(super) fn exhaustion(
    mut node: Node<'_>,
    s: &str,
    pending: &str,
    forward: Option<(&str, &str)>,
) -> Path {
    let root = node
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .is_some_and(|p| {
            matches!(
                p.kind(),
                "function_declaration" | "method_declaration" | "func_literal"
            )
        });
    while let Some(next) = node.next_named_sibling() {
        node = next;
        if let Some(path) = leftovers(next, s, pending, pending) {
            return path;
        }
        if let Some((out, key)) = forward {
            let field = format!("{out}.{key}");
            if let Some(path) = leftovers(next, s, out, &field) {
                return path;
            }
            if next.kind() == "return_statement"
                && children(next)
                    .flat_map(children)
                    .any(|v| text(v, s) == out || compact(v, s) == field)
            {
                return Path::Return;
            }
            if mentions(next, s, out) {
                return Path::Uncertain;
            }
        }
        if next.kind() == "return_statement" {
            if children(next).flat_map(children).any(|v| {
                v.kind() == "call_expression"
                    && matches!(
                        super::selector(v, s),
                        Some(("fmt", "Errorf") | ("errors", "New"))
                    )
            }) {
                return Path::Checked;
            }
            if children(next)
                .flat_map(children)
                .any(|v| text(v, s) == pending)
            {
                return Path::Return;
            }
            if matches!(
                compact(next, s).as_str(),
                "returnnil" | "returnnil,nil" | "return"
            ) {
                return Path::Discard;
            }
        }
        if mentions(next, s, pending)
            || !matches!(
                next.kind(),
                "comment"
                    | "expression_statement"
                    | "short_var_declaration"
                    | "assignment_statement"
            )
        {
            return Path::Uncertain;
        }
    }
    if root {
        Path::Discard
    } else {
        Path::Uncertain
    }
}
