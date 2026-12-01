use super::{ancestors, children, parse, text, walk, SubjectSymbols};
use std::collections::BTreeMap;
use tree_sitter::Node;

pub(crate) fn go(source: &str) -> Option<SubjectSymbols> {
    let tree = parse(tree_sitter_go::LANGUAGE.into(), source)?;
    let root = tree.root_node();
    let namespace = children(root)
        .find(|node| node.kind() == "package_clause")
        .and_then(|node| children(node).next())
        .and_then(|node| text(node, source))?;
    let mut symbols = SubjectSymbols {
        namespace: namespace.to_owned(),
        ..Default::default()
    };
    let mut bindings: Bindings = BTreeMap::new();
    let mut references = Vec::new();
    walk(root, |node| {
        let Some(parent) = node.parent() else { return };
        match node.kind() {
            "function_declaration"
            | "type_spec"
            | "type_alias"
            | "var_spec"
            | "const_spec"
            | "parameter_declaration"
            | "type_parameter_declaration"
            | "variadic_parameter_declaration" => {
                let mut cursor = node.walk();
                for name in node
                    .children_by_field_name("name", &mut cursor)
                    .filter_map(|name| text(name, source))
                {
                    if is_function_type_parameter(node) {
                        continue;
                    }
                    if let Some(scope) = local_go_scope(node) {
                        bind(&mut bindings, scope, name, binding_start(node));
                    } else if !matches!(
                        node.kind(),
                        "parameter_declaration" | "type_parameter_declaration"
                    ) {
                        symbols.declarations.insert(name.to_owned());
                    }
                }
            }
            "short_var_declaration" => {
                if let (Some(scope), Some(left)) =
                    (local_go_scope(node), node.child_by_field_name("left"))
                {
                    bind_identifiers(&mut bindings, scope, left, source, node.end_byte());
                }
            }
            "type_switch_statement" => {
                if let Some(alias) = node.child_by_field_name("alias") {
                    bind_identifiers(&mut bindings, node, alias, source, alias.end_byte());
                }
            }
            "receive_statement" if declares_range_variables(node) => {
                if let (Some(scope), Some(left)) =
                    (local_go_scope(node), node.child_by_field_name("left"))
                {
                    bind_identifiers(&mut bindings, scope, left, source, node.end_byte());
                }
            }
            "range_clause" if declares_range_variables(node) => {
                if let (Some(scope), Some(left)) =
                    (local_go_scope(node), node.child_by_field_name("left"))
                {
                    bind_identifiers(&mut bindings, scope, left, source, node.end_byte());
                }
            }
            "call_expression" => {
                if let Some(function) = node
                    .child_by_field_name("function")
                    .filter(|node| node.kind() == "identifier")
                {
                    if let Some(name) = text(function, source) {
                        references.push((node, name));
                    }
                }
            }
            "identifier" if is_go_value_use(node, parent) => {
                if let Some(name) = text(node, source) {
                    references.push((node, name));
                }
            }
            "type_identifier"
                if parent.kind() != "qualified_type"
                    && parent.child_by_field_name("name") != Some(node) =>
            {
                if let Some(name) = text(node, source) {
                    references.push((node, name));
                }
            }
            _ => {}
        }
    });
    for (node, name) in references {
        if !ancestors(node).any(|scope| {
            bindings
                .get(&scope.id())
                .and_then(|names| names.get(name))
                .is_some_and(|from| *from <= node.start_byte())
        }) {
            symbols.references.insert(name.to_owned());
        }
    }
    Some(symbols)
}

type Bindings<'s> = BTreeMap<usize, BTreeMap<&'s str, usize>>;

fn bind<'s>(bindings: &mut Bindings<'s>, scope: Node<'_>, name: &'s str, from: usize) {
    let entry = bindings
        .entry(scope.id())
        .or_default()
        .entry(name)
        .or_insert(from);
    *entry = (*entry).min(from);
}

fn bind_identifiers<'s>(
    bindings: &mut Bindings<'s>,
    scope: Node<'_>,
    left: Node<'_>,
    source: &'s str,
    from: usize,
) {
    for name in children(left)
        .filter(|node| node.kind() == "identifier")
        .filter_map(|node| text(node, source))
    {
        bind(bindings, scope, name, from);
    }
}

fn declares_range_variables(node: Node<'_>) -> bool {
    let mut cursor = node.walk();
    let declares = node.children(&mut cursor).any(|child| child.kind() == ":=");
    declares
}

fn binding_start(node: Node<'_>) -> usize {
    match node.kind() {
        "var_spec" | "const_spec" => node.end_byte(),
        _ => node.start_byte(),
    }
}

fn is_go_value_use(node: Node<'_>, parent: Node<'_>) -> bool {
    match parent.kind() {
        "expression_list" => parent.parent().is_some_and(|container| {
            !matches!(
                container.kind(),
                "short_var_declaration"
                    | "range_clause"
                    | "receive_statement"
                    | "type_switch_statement"
            ) || (container.child_by_field_name("left") != Some(parent)
                && container.child_by_field_name("alias") != Some(parent))
        }),
        "binary_expression"
        | "unary_expression"
        | "index_expression"
        | "slice_expression"
        | "parenthesized_expression"
        | "argument_list"
        | "return_statement" => parent.child_by_field_name("name") != Some(node),
        "selector_expression" => parent.child_by_field_name("operand") == Some(node),
        "if_statement" | "for_statement" => parent.child_by_field_name("condition") == Some(node),
        _ => false,
    }
}

fn is_function_type_parameter(node: Node<'_>) -> bool {
    node.parent()
        .and_then(|list| list.parent())
        .is_some_and(|owner| owner.kind() == "function_type")
}

fn local_go_scope(node: Node<'_>) -> Option<Node<'_>> {
    ancestors(node).find(|ancestor| {
        matches!(
            ancestor.kind(),
            "block"
                | "function_declaration"
                | "method_declaration"
                | "func_literal"
                | "if_statement"
                | "for_statement"
                | "expression_switch_statement"
                | "type_switch_statement"
                | "expression_case"
                | "default_case"
                | "type_case"
                | "communication_case"
        )
    })
}
