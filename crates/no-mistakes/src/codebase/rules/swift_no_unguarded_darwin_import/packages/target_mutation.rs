use super::text;
use tree_sitter::Node;

pub(super) fn targets_may_change(
    root: Node<'_>,
    arguments: Node<'_>,
    binding: &str,
    source: &str,
) -> bool {
    let mut cursor = root.walk();
    loop {
        let node = cursor.node();
        if node != arguments {
            if member(node, source).is_some_and(|(receiver, member)| {
                member == "targets"
                    && text(receiver, source) == Some(binding)
                    && !reads_array_metadata(node, source)
            }) {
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

fn reads_array_metadata(targets: Node<'_>, source: &str) -> bool {
    targets
        .parent()
        .and_then(|parent| member(parent, source))
        .is_some_and(|(receiver, name)| {
            receiver == targets
                && matches!(
                    name,
                    "count" | "isEmpty" | "startIndex" | "endIndex" | "indices" | "capacity"
                )
        })
}

fn member<'a, 'tree>(node: Node<'tree>, source: &'a str) -> Option<(Node<'tree>, &'a str)> {
    if node.kind() != "navigation_expression" {
        return None;
    }
    let suffix = node.child_by_field_name("suffix")?;
    let name = suffix.child_by_field_name("suffix")?;
    Some((node.child_by_field_name("target")?, text(name, source)?))
}
