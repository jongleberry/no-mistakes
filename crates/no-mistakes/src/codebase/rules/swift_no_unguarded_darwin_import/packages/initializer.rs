use tree_sitter::{Node, Parser};

#[path = "package_binding.rs"]
mod package_binding;
#[path = "target_mutation.rs"]
mod target_mutation;
#[path = "tools_version.rs"]
mod tools_version;

pub(super) struct Initializer {
    pub(super) argument_bounds: (usize, usize),
    pub(super) supports_single_target_root: bool,
    pub(super) targets_may_change: bool,
}

pub(super) fn parse(source: &str) -> Option<Initializer> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .ok()?;
    let tree = parser.parse(source, None)?;
    let root = tree.root_node();
    let (args, binding) = package_initializer(root, source)?;
    Some(Initializer {
        argument_bounds: (args.start_byte(), args.end_byte().checked_sub(1)?),
        supports_single_target_root: tools_version::supports_single_target_root(source),
        targets_may_change: target_mutation::targets_may_change(root, args, binding, source),
    })
}

fn package_initializer<'a, 'tree>(
    root: Node<'tree>,
    source: &'a str,
) -> Option<(Node<'tree>, &'a str)> {
    let mut package = None;
    let mut cursor = root.walk();
    for declaration in root
        .named_children(&mut cursor)
        .filter(|node| node.kind() == "property_declaration")
    {
        let mut cursor = declaration.walk();
        for value in declaration.children_by_field_name("value", &mut cursor) {
            let Some(args) = package_arguments(value, source) else {
                continue;
            };
            let mut names_cursor = declaration.walk();
            let mut names = declaration.children_by_field_name("name", &mut names_cursor);
            let name = names.next()?.child_by_field_name("bound_identifier")?;
            if names.next().is_some()
                || package.replace((args, identifier(name, source)?)).is_some()
            {
                return None;
            }
        }
    }
    let (args, binding) = package?;
    (!args.has_error()).then_some((args, binding))
}

fn package_arguments<'tree>(value: Node<'tree>, source: &str) -> Option<Node<'tree>> {
    let value = ungroup(value);
    if !matches!(value.kind(), "call_expression" | "constructor_expression") {
        return None;
    }
    let mut cursor = value.walk();
    let mut children = value
        .named_children(&mut cursor)
        .filter(|node| !node.is_extra());
    if !is_package_constructor(children.next()?, source) {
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
        && text(args, source)?.ends_with(')'))
    .then_some(args)
}

fn is_package_constructor(callee: Node<'_>, source: &str) -> bool {
    let callee = ungroup(callee);
    let package_type = match member(callee, source) {
        Some((receiver, "init")) => ungroup(receiver),
        _ => callee,
    };
    match member(package_type, source) {
        Some((module, "Package")) => {
            identifier(ungroup(module), source) == Some("PackageDescription")
        }
        Some(_) => false,
        None => identifier(package_type, source) == Some("Package"),
    }
}

fn ungroup(mut node: Node<'_>) -> Node<'_> {
    while let Some(inner) = grouped_value(node) {
        node = inner;
    }
    node
}

fn text<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    source.get(node.byte_range())
}

fn identifier<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    Some(text(node, source)?.trim_matches('`'))
}

fn grouped_value(node: Node<'_>) -> Option<Node<'_>> {
    if node.kind() != "tuple_expression" {
        return None;
    }
    let value = node.child_by_field_name("value")?;
    let mut cursor = node.walk();
    let mut children = node
        .named_children(&mut cursor)
        .filter(|child| !child.is_extra());
    (children.next() == Some(value) && children.next().is_none()).then_some(value)
}

fn member<'a, 'tree>(node: Node<'tree>, source: &'a str) -> Option<(Node<'tree>, &'a str)> {
    if node.kind() != "navigation_expression" {
        return None;
    }
    let suffix = node.child_by_field_name("suffix")?;
    let name = suffix.child_by_field_name("suffix")?;
    Some((
        node.child_by_field_name("target")?,
        identifier(name, source)?,
    ))
}
