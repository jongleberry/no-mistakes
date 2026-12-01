use super::{ancestors, children, parse, text, walk, SubjectSymbols};
#[path = "go_scopes.rs"]
mod scopes;
use scopes::{
    bind, bind_identifiers, binding_start, declares_range_variables, is_signature_only_parameter,
    local_go_scope, receiver_type_parameters, Bindings,
};
use std::collections::{BTreeMap, BTreeSet};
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
    let mut receiver_declarations = BTreeSet::new();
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
                    .filter(|name| *name != "_")
                {
                    if is_signature_only_parameter(node) {
                        continue;
                    }
                    if let Some(scope) = local_go_scope(node) {
                        bind(&mut bindings, scope, name, binding_start(node, scope));
                    } else if !matches!(
                        node.kind(),
                        "parameter_declaration" | "type_parameter_declaration"
                    ) {
                        symbols.declarations.insert(name.to_owned());
                    }
                }
            }
            "method_declaration" => {
                if let Some(method_name) = node.child_by_field_name("name") {
                    for parameter in receiver_type_parameters(node) {
                        receiver_declarations.insert(parameter.id());
                        if let Some(name) = text(parameter, source).filter(|name| *name != "_") {
                            bind(&mut bindings, node, name, method_name.end_byte());
                        }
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
                    for case in children(node)
                        .filter(|child| matches!(child.kind(), "type_case" | "default_case"))
                    {
                        if let Some(body) =
                            children(case).find(|child| child.kind() == "statement_list")
                        {
                            bind_identifiers(&mut bindings, body, alias, source, body.start_byte());
                        }
                    }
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
                    && parent.child_by_field_name("name") != Some(node)
                    && !receiver_declarations.contains(&node.id()) =>
            {
                if let Some(name) = text(node, source) {
                    references.push((node, name));
                }
            }
            _ => {}
        }
    });
    for (node, name) in references {
        if name != "_"
            && !ancestors(node).any(|scope| {
                bindings
                    .get(&scope.id())
                    .and_then(|names| names.get(name))
                    .is_some_and(|from| *from <= node.start_byte())
            })
        {
            symbols.references.insert(name.to_owned());
        }
    }
    Some(symbols)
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
                || (matches!(container.kind(), "receive_statement" | "range_clause")
                    && !declares_range_variables(container))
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

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "go_symbols_tests.rs"]
mod tests;
