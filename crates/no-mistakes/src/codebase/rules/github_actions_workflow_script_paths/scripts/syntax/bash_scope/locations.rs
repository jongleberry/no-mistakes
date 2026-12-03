use tree_sitter::Node;

pub(super) fn case_pattern(script: &str, node: Node<'_>) -> Option<(usize, usize)> {
    if node.kind() != "case_item" || node.has_error() {
        return None;
    }
    let mut cursor = node.walk();
    let close = node.children(&mut cursor).find(|child| child.kind() == ")")?;
    let start = node.start_byte();
    let end = close.end_byte();
    (!script[start..end].contains(['$', '`'])).then_some((start, end))
}

pub(super) fn guarded_directory(script: &str, node: Node<'_>) -> Option<usize> {
    let name = node.child_by_field_name("name")?;
    let parent = node.parent().filter(|parent| parent.kind() == "list")?;
    match &script[name.byte_range()] {
        "pushd" => Some(name.start_byte()),
        "cd" if parent.child(1).is_some_and(|operator| operator.kind() == "||") => {
            Some(name.start_byte())
        }
        _ => None,
    }
}
