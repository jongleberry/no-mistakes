use tree_sitter::Node;

pub(super) fn is_temp_path(node: Node<'_>, source: &str) -> bool {
    let text = &source[node.byte_range()];
    text.contains("GetTempPath") || text.contains("GetTempFileName")
}

pub(super) fn is_root_anchor(node: Node<'_>, source: &str) -> bool {
    if is_temp_path(node, source) {
        return false;
    }
    let text = source[node.byte_range()].trim();
    text.ends_with(".FullName")
        || text.ends_with(".BaseDirectory")
        || text.contains("GetCurrentDirectory(")
        || text.contains("GetDirectoryName(")
        || text.contains("GetFullPath(")
        || text == "sourceFile"
}

pub(super) fn is_anchor_array(node: Node<'_>, source: &str) -> bool {
    if !matches!(
        node.kind(),
        "array_creation_expression"
            | "implicit_array_creation_expression"
            | "collection_expression"
    ) {
        return false;
    }
    let init = if node.kind() == "collection_expression" {
        Some(node)
    } else {
        let mut c = node.walk();
        let found = node
            .named_children(&mut c)
            .find(|n| n.kind() == "initializer_expression");
        found
    };
    let Some(init) = init else { return false };
    let mut c = init.walk();
    let mut items = init.named_children(&mut c);
    let Some(only) = items.next() else {
        return false;
    };
    items.next().is_none() && is_root_anchor(only, source)
}
