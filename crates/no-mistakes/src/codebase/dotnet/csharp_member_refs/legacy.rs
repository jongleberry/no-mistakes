use super::receiver_shape::member_name;
use tree_sitter::Node;

pub(super) fn first_named(node: Node<'_>) -> Option<Node<'_>> {
    node.named_children(&mut node.walk())
        .find(|child| !child.is_extra())
}

pub(super) fn access_parts<'a>(node: Node<'a>, source: &'a str) -> Option<(Node<'a>, &'a str)> {
    if node.kind() == "member_access_expression" {
        let expr = node.child_by_field_name("expression")?;
        let member = member_name(node.child_by_field_name("name")?, source)?;
        return Some((expr, member));
    }
    let mut cursor = node.walk();
    let mut children = node
        .named_children(&mut cursor)
        .filter(|child| !child.is_extra());
    let expr = children.next()?;
    let binding = children.next()?;
    let member = member_name(binding, source)?;
    Some((expr, member))
}

pub(super) fn extract_type_name(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "identifier" => {
            let ident = clean_ident(node, source);
            (ident != "var" && !ident.is_empty()).then_some(ident)
        }
        "generic_name" => {
            let mut cursor = node.walk();
            let found = node
                .named_children(&mut cursor)
                .find(|c| c.kind() == "identifier")
                .map(|c| clean_ident(c, source))
                .filter(|s| !s.is_empty());
            found
        }
        "nullable_type" => first_named(node).and_then(|c| extract_type_name(c, source)),
        "qualified_name" => node
            .child_by_field_name("name")
            .and_then(|c| extract_type_name(c, source)),
        _ => None,
    }
}

pub(super) fn clean_ident(node: Node<'_>, source: &str) -> String {
    source[node.byte_range()]
        .trim_start_matches('@')
        .to_string()
}
