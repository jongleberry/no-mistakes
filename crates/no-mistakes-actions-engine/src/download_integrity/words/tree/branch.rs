use tree_sitter::Node;

/// Within the nearest conditional arm, later commands can rely on a direct
/// exec. Outside it, the arm might never have run.
pub(super) fn end(mut node: Node<'_>) -> Option<usize> {
    while let Some(parent) = node.parent() {
        match parent.kind() {
            "function_definition" => break,
            "case_item" | "do_group" | "elif_clause" | "else_clause" => {
                return Some(parent.end_byte())
            }
            "list" if parent.named_child(0) != Some(node) => return Some(chain_end(parent)),
            "if_statement" => {
                let mut cursor = parent.walk();
                if !parent
                    .children_by_field_name("condition", &mut cursor)
                    .any(|child| child == node)
                {
                    return Some(
                        parent
                            .named_children(&mut cursor)
                            .find(|child| matches!(child.kind(), "elif_clause" | "else_clause"))
                            .map_or(parent.end_byte(), |child| child.start_byte()),
                    );
                }
            }
            _ => {}
        }
        node = parent;
    }
    None
}

// Bash lists associate to the left. A later && operand implies every
// previous && operand ran, but || allows an earlier success to bypass exec.
fn chain_end(mut list: Node<'_>) -> usize {
    let and = |node: Node<'_>| {
        node.children(&mut node.walk())
            .any(|child| child.kind() == "&&")
    };
    if and(list) {
        // The grammar wraps the preceding list when its last command
        // redirects stdout, e.g. `cd d && exec >out && curl ...`.
        while let Some(next) = list.parent() {
            match next.kind() {
                "redirected_statement" => list = next,
                "list" if and(next) => list = next,
                _ => break,
            }
        }
    }
    list.end_byte()
}
