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

pub(super) fn local_bindings<'tree>(node: Node<'tree>, names: &mut Vec<Node<'tree>>) {
    if let Some(name) = syntax::function_name(node) {
        names.push(name);
        return;
    }
    if syntax::closure(node) {
        return;
    }
    let field = match node.kind() {
        "variable_declarator" | "variable_declaration" | "enhanced_for_statement" => "name",
        "assignment" | "assignment_expression" | "short_var_declaration" | "foreach_statement" => {
            "left"
        }
        "for" | "for_statement" => "pattern",
        "range_clause" => "left",
        _ => "",
    };
    if let Some(binding) = node.child_by_field_name(field) {
        collect_target(binding, names);
    }
    for child in children(node) {
        local_bindings(child, names);
    }
}

fn collect_target<'tree>(node: Node<'tree>, names: &mut Vec<Node<'tree>>) {
    match node.kind() {
        "identifier" | "simple_identifier" | "variable_name" | "name" => names.push(node),
        "expression_list" | "pattern" | "tuple_pattern" | "list_pattern" => {
            for child in children(node) {
                collect_target(child, names);
            }
        }
        _ => {}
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
