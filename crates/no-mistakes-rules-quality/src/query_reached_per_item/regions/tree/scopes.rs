use super::{children, syntax, Node};

pub(super) fn definition_name(node: Node<'_>, name: &str) -> String {
    if node.child_by_field_name("receiver").is_some() || node.kind() == "singleton_method" {
        return format!("{name}\0{}", node.start_byte());
    }
    let mut parent = node.parent();
    while let Some(ancestor) = parent {
        if syntax::function_name(ancestor).is_some() || syntax::closure(ancestor) {
            return format!("{name}\0{}", node.start_byte());
        }
        if matches!(
            ancestor.kind(),
            "class_body"
                | "declaration_list"
                | "interface_body"
                | "enum_body"
                | "do_block"
                | "class"
                | "module"
        ) {
            return format!("{name}\0scope:{}", ancestor.start_byte());
        }
        parent = ancestor.parent();
    }
    name.to_owned()
}

pub(super) fn possible_bindings<'tree>(
    node: Node<'tree>,
    names: &mut Vec<Node<'tree>>,
    nested_definitions: bool,
) {
    if let Some(name) = syntax::function_name(node) {
        if nested_definitions {
            names.push(name);
        }
        return;
    }
    if matches!(
        node.kind(),
        "class"
            | "class_declaration"
            | "interface_declaration"
            | "struct_declaration"
            | "module"
            | "namespace_definition"
            | "namespace_declaration"
    ) {
        names.extend(node.child_by_field_name("name"));
        return;
    }
    if syntax::closure(node)
        || node
            .parent()
            .is_some_and(|parent| syntax::iterator_body(parent, node))
    {
        return;
    }
    if matches!(
        node.kind(),
        "identifier" | "simple_identifier" | "variable_name" | "name" | "alias"
    ) && !super::calls::is_callee_name(node)
    {
        names.push(node);
    }
    for child in children(node) {
        possible_bindings(child, names, nested_definitions);
    }
}

type Names<'a> = std::collections::HashSet<&'a str>;

pub(super) fn declarations<'a>(
    node: Node<'_>,
    source: &'a str,
    extension: &str,
) -> (Names<'a>, Names<'a>) {
    let mut types = Names::new();
    let mut values = Names::new();
    let mut names = std::collections::HashSet::new();
    let mut nodes = vec![node];
    while let Some(node) = nodes.pop() {
        if let Some(name) = syntax::function_name(node) {
            names.insert(super::text(name, source));
        }
        if extension == "go" {
            // A value binding anywhere in the file makes the conversion ambiguous.
            if node.kind() == "identifier" {
                values.insert(super::text(node, source));
            }
            if matches!(node.kind(), "type_spec" | "type_alias")
                && node
                    .parent()
                    .and_then(|parent| parent.parent())
                    .is_some_and(|owner| owner.kind() == "source_file")
            {
                types.extend(
                    node.child_by_field_name("name")
                        .map(|name| super::text(name, source)),
                );
            }
        }
        nodes.extend(children(node));
    }
    types.retain(|name| !values.contains(name));
    (names, types)
}
