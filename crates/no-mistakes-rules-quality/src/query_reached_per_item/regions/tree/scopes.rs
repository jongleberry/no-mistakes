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
        // A Go method belongs to its receiver, never to the package namespace.
        if let Some(name) = syntax::function_name(node)
            .filter(|_| extension != "go" || node.kind() == "function_declaration")
        {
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

// A function name in a callback position refers to the package declaration
// only if no enclosing Go scope has introduced a nearer binding at that point.
pub(super) fn go_local<'a>(mut node: Node<'a>, source: &str, name: &str) -> Option<Node<'a>> {
    while let Some(parent) = node.parent() {
        if parent.kind() == "source_file" {
            break;
        }
        if parent.kind() == "type_switch_statement"
            && matches!(node.kind(), "type_case" | "default_case")
            && go_left(parent, "alias", source, name)
        {
            return Some(parent);
        }
        // Look only at earlier declarations in the current scope. In particular,
        // a short declaration is still out of scope on its own right-hand side.
        if let Some(binding) = children(parent)
            .take_while(|child| *child != node)
            .filter_map(|child| go_declares(child, source, name))
            .last()
        {
            return Some(binding);
        }
        node = parent;
    }
    None
}

// Function types and function literals still require callback analysis.
fn go_declares<'a>(node: Node<'a>, source: &str, name: &str) -> Option<Node<'a>> {
    match node.kind() {
        "parameter_list"
        | "type_parameter_list"
        | "var_declaration"
        | "var_spec_list"
        | "const_declaration"
        | "type_declaration"
        | "labeled_statement" => children(node).find_map(|child| go_declares(child, source, name)),
        "for_clause" => node
            .child_by_field_name("initializer")
            .and_then(|init| go_declares(init, source, name)),
        "short_var_declaration" => {
            let index = children(node.child_by_field_name("left")?)
                .filter(|id| !id.is_extra())
                .position(|id| super::text(id, source) == name)?;
            Some(super::callbacks::go_initializer(node, "right", index))
        }
        "range_clause" | "receive_statement" => go_left(node, "left", source, name).then_some(node),
        "parameter_declaration"
        | "variadic_parameter_declaration"
        | "type_parameter_declaration"
        | "var_spec"
        | "const_spec"
        | "type_spec"
        | "type_alias" => {
            let mut cursor = node.walk();
            let index = node
                .children_by_field_name("name", &mut cursor)
                .position(|id| super::text(id, source) == name)?;
            Some(
                node.child_by_field_name("type")
                    .filter(|ty| ty.kind() == "function_type")
                    .unwrap_or_else(|| super::callbacks::go_initializer(node, "value", index)),
            )
        }
        _ => None,
    }
}

fn go_left(node: Node<'_>, field: &str, source: &str, name: &str) -> bool {
    node.child_by_field_name(field).is_some_and(|list| {
        children(list).any(|id| id.kind() == "identifier" && super::text(id, source) == name)
    })
}
