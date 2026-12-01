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

pub(super) fn function_values<'a>(
    node: Node<'_>,
    source: &'a str,
) -> std::collections::HashSet<&'a str> {
    let mut names = std::collections::HashSet::new();
    let mut nodes = vec![node];
    while let Some(node) = nodes.pop() {
        if let Some(name) = syntax::function_name(node) {
            names.insert(super::text(name, source));
        }
        nodes.extend(children(node));
    }
    names
}
