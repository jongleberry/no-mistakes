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
            if node.kind() == "simple_identifier"
                && text(node, source) == Some(binding)
                && reference_may_change_targets(node, source)
            {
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

fn reference_may_change_targets(reference: Node<'_>, source: &str) -> bool {
    let expression = enclosing_group(reference);
    let Some(parent) = expression.parent() else {
        return false;
    };
    if let Some((receiver, name)) = member(parent, source) {
        return receiver == expression
            && (name == "self" || (name == "targets" && !reads_array_metadata(parent, source)));
    }
    parent.child_by_field_name("name") != Some(expression)
        && !matches!(
            parent.kind(),
            "pattern" | "navigation_suffix" | "value_argument_label" | "identifier"
        )
}

fn enclosing_group(mut expression: Node<'_>) -> Node<'_> {
    while let Some(parent) = expression.parent() {
        if parent.kind() != "tuple_expression"
            || parent.child_by_field_name("value") != Some(expression)
            || parent.named_child_count() != 1
        {
            break;
        }
        expression = parent;
    }
    expression
}

fn reads_array_metadata(targets: Node<'_>, source: &str) -> bool {
    let expression = enclosing_group(targets);
    expression
        .parent()
        .and_then(|parent| member(parent, source))
        .is_some_and(|(receiver, name)| {
            receiver == expression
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
