use tree_sitter::{Node, Parser};

pub(super) fn find_package_call(source: &str) -> Option<(usize, usize)> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .ok()?;
    let tree = parser.parse(source, None)?;
    let root = tree.root_node();
    let mut package = None;
    let mut cursor = root.walk();
    for declaration in root
        .named_children(&mut cursor)
        .filter(|node| node.kind() == "property_declaration")
    {
        let mut cursor = declaration.walk();
        for value in declaration.children_by_field_name("value", &mut cursor) {
            if let Some(args) = package_arguments(value, source) {
                if package.replace(args).is_some() {
                    return None;
                }
            }
        }
    }
    let args = package?;
    if args.has_error() {
        return None;
    }
    Some((args.start_byte(), args.end_byte().checked_sub(1)?))
}

fn package_arguments<'tree>(value: Node<'tree>, source: &str) -> Option<Node<'tree>> {
    if !matches!(value.kind(), "call_expression" | "constructor_expression") {
        return None;
    }
    let mut cursor = value.walk();
    let mut children = value
        .named_children(&mut cursor)
        .filter(|node| !node.is_extra());
    let name = children.next()?.utf8_text(source.as_bytes()).ok()?;
    if !matches!(name, "Package" | "PackageDescription.Package") {
        return None;
    }
    let suffix = children.next()?;
    if suffix.kind() != "call_suffix" {
        return None;
    }
    let mut cursor = suffix.walk();
    let mut children = suffix
        .named_children(&mut cursor)
        .filter(|node| !node.is_extra());
    let args = children.next()?;
    (args.kind() == "value_arguments"
        && children.next().is_none()
        && args.utf8_text(source.as_bytes()).ok()?.ends_with(')'))
    .then_some(args)
}
