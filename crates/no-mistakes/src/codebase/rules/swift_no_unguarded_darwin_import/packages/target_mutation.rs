use super::text;
use tree_sitter::Node;

pub(super) fn targets_mutated(
    root: Node<'_>,
    arguments: Node<'_>,
    binding: &str,
    source: &str,
) -> bool {
    let mut cursor = root.walk();
    loop {
        let node = cursor.node();
        if node != arguments {
            if targets_write(node, binding, source) == Some(true) {
                return true;
            }
            if cursor.goto_first_child() {
                continue;
            }
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return false;
            }
        }
    }
}

fn targets_write(node: Node<'_>, binding: &str, source: &str) -> Option<bool> {
    let target = match node.kind() {
        "assignment" => node.child_by_field_name("target")?.named_child(0)?,
        "prefix_expression" => {
            let operation = node.child_by_field_name("operation")?;
            if text(operation, source)? != "&" {
                return Some(false);
            }
            node.child_by_field_name("target")?
        }
        "call_expression" => {
            let callee = node.named_child(0)?;
            let (receiver, method) = member(callee, source)?;
            if !matches!(
                method,
                "append"
                    | "insert"
                    | "remove"
                    | "removeAll"
                    | "removeFirst"
                    | "removeLast"
                    | "removeSubrange"
                    | "replaceSubrange"
                    | "popLast"
                    | "sort"
                    | "swapAt"
                    | "reverse"
                    | "shuffle"
                    | "partition"
                    | "withUnsafeMutableBufferPointer"
            ) {
                return Some(false);
            }
            receiver
        }
        _ => return None,
    };
    Some(is_targets_path(target, binding, source))
}

fn is_targets_path(mut node: Node<'_>, binding: &str, source: &str) -> bool {
    loop {
        if let Some((receiver, member)) = member(node, source) {
            if member == "targets" && text(receiver, source) == Some(binding) {
                return true;
            }
            node = receiver;
        } else if node.kind() == "call_expression" {
            let Some(callee) = node.named_child(0) else {
                return false;
            };
            node = callee;
        } else {
            return false;
        }
    }
}

fn member<'a, 'tree>(node: Node<'tree>, source: &'a str) -> Option<(Node<'tree>, &'a str)> {
    if node.kind() != "navigation_expression" {
        return None;
    }
    let suffix = node.child_by_field_name("suffix")?;
    let name = suffix.child_by_field_name("suffix")?;
    Some((node.child_by_field_name("target")?, text(name, source)?))
}
