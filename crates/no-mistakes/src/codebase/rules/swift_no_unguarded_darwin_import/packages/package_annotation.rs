use super::{identifier, text};
use tree_sitter::Node;

pub(super) fn package_type<'tree>(declaration: Node<'tree>, source: &str) -> Option<Node<'tree>> {
    let mut cursor = declaration.walk();
    let annotation = declaration
        .named_children(&mut cursor)
        .filter(|node| node.kind() == "type_annotation")
        .filter_map(|node| node.child_by_field_name("name"))
        .find(|node| is_package_type(*node, source));
    annotation
}

fn is_package_type(mut node: Node<'_>, source: &str) -> bool {
    while node.kind() == "optional_type" {
        let Some(wrapped) = node.child_by_field_name("wrapped") else {
            return false;
        };
        node = wrapped;
    }
    if node.kind() != "user_type" {
        return false;
    }
    let mut cursor = node.walk();
    let mut names = node
        .named_children(&mut cursor)
        .filter(|child| !child.is_extra())
        .map(|child| identifier(child, source));
    matches!(
        (names.next(), names.next(), names.next()),
        (Some(Some("Package")), None, None)
            | (
                Some(Some("PackageDescription")),
                Some(Some("Package")),
                None
            )
    )
}

pub(super) fn is_implicit_init(callee: Node<'_>, source: &str) -> bool {
    callee.kind() == "prefix_expression"
        && callee
            .child_by_field_name("operation")
            .and_then(|node| text(node, source))
            == Some(".")
        && callee
            .child_by_field_name("target")
            .and_then(|node| identifier(node, source))
            == Some("init")
}
