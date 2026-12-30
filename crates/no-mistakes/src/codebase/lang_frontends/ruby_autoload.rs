// Ruby requires the registered feature only on first constant access.
// Keep that dependency even when another test loads the feature directly.
pub(super) fn autoload_path<'a>(source: &'a str, node: tree_sitter::Node<'_>) -> Option<&'a str> {
    if node.kind() != "call"
        || &source[node.child_by_field_name("method")?.byte_range()] != "autoload"
    {
        return None;
    }
    let args = node.child_by_field_name("arguments")?;
    let mut cursor = args.walk();
    let mut values = args.named_children(&mut cursor).filter(|n| !n.is_extra());
    let name = values.next()?;
    let path = values.next()?;
    if name.kind() != "simple_symbol" || path.kind() != "string" || path.named_child_count() != 1 {
        return None;
    }
    let content = path.named_child(0)?;
    (content.kind() == "string_content").then(|| &source[content.byte_range()])
}
