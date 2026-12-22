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
    loop {
        while let Some(next) = node.next_named_sibling() {
            if next.kind() == "return_statement"
                && children(next).next().is_none()
                && (named_result(next, s, pending)
                    || forward.is_some_and(|(out, _)| named_result(next, s, out)))
            {
                return Path::Return;
            }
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
            if mentions(next, s, pending) {
                return Path::Uncertain;
            }
            if !matches!(
                next.kind(),
                "comment"
                    | "expression_statement"
                    | "short_var_declaration"
                    | "assignment_statement"
            ) {
                return Path::Preserve;
            }
        }
        let Some(block) = node.parent().and_then(|list| list.parent()) else {
            return Path::Preserve;
        };
        let Some(owner) = block.parent() else {
            return Path::Preserve;
        };
        node = match owner.kind() {
            "function_declaration" | "method_declaration" | "func_literal" => return Path::Discard,
            "if_statement" => {
                let mut outer = owner;
                while let Some(parent) = outer.parent().filter(|p| p.kind() == "if_statement") {
                    outer = parent;
                }
                outer
            }
            "statement_list" => block,
            _ => return Path::Preserve,
        };
    }
}

pub(super) fn named_result(node: Node<'_>, s: &str, name: &str) -> bool {
    let Some(result) = std::iter::successors(node.parent(), Node::parent)
        .find(|n| {
            matches!(
                n.kind(),
                "function_declaration" | "method_declaration" | "func_literal"
            )
        })
        .and_then(|f| f.child_by_field_name("result"))
    else {
        return false;
    };
    children(result).any(|p| {
        let mut cursor = p.walk();
        let found = p
            .children_by_field_name("name", &mut cursor)
            .any(|id| text(id, s) == name);
        found
    })
}
