use super::{ancestors, children, parsed, text, walk, SubjectSymbols};
#[path = "go_scopes.rs"]
mod scopes;
use scopes::{
    bind, bind_identifiers, binding_start, declares_range_variables, is_signature_only_parameter,
    local_go_scope, receiver_type_parameters, Bindings,
};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Tree};

pub(crate) fn go(source: &str) -> Option<SubjectSymbols> {
    parsed(tree_sitter_go::LANGUAGE.into(), source, |root| {
        go_symbols(root, source)
    })
}

/// The same names from a tree the caller already parsed.
pub(crate) fn go_names(tree: &Tree, source: &str) -> Option<SubjectSymbols> {
    go_symbols(tree.root_node(), source)
}

fn go_symbols(root: Node<'_>, source: &str) -> Option<SubjectSymbols> {
    let namespace = children(root)
        .find(|node| node.kind() == "package_clause")
        .and_then(|node| children(node).next())
        .map(|node| text(node, source))?;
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
                    .map(|name| text(name, source))
                    .filter(|name| *name != "_")
                {
                    if is_signature_only_parameter(node) {
                        continue;
                    }
                    if let Some(scope) = local_go_scope(node) {
                        bind(&mut bindings, scope, name, binding_start(node, scope));
                    } else {
                        symbols.declarations.insert(name.to_owned());
                    }
                }
            }
            "method_declaration" => {
                let from = node
                    .child_by_field_name("name")
                    .map_or(node.start_byte(), |name| name.end_byte());
                for parameter in receiver_type_parameters(node) {
                    receiver_declarations.insert(parameter.id());
                    bind(&mut bindings, node, text(parameter, source), from);
                }
            }
            "type_switch_statement" => {
                if let Some(alias) = node.child_by_field_name("alias") {
                    for body in children(node)
                        .filter(|child| matches!(child.kind(), "type_case" | "default_case"))
                        .filter_map(|case| {
                            children(case).find(|child| child.kind() == "statement_list")
                        })
                    {
                        bind_identifiers(&mut bindings, body, alias, source, body.start_byte());
                    }
                }
            }
            "short_var_declaration" | "receive_statement" | "range_clause"
                if node.kind() == "short_var_declaration" || declares_range_variables(node) =>
            {
                if let Some((scope, left)) =
                    local_go_scope(node).zip(node.child_by_field_name("left"))
                {
                    bind_identifiers(&mut bindings, scope, left, source, node.end_byte());
                }
            }
            "call_expression" => references.extend(
                node.child_by_field_name("function")
                    .filter(|node| node.kind() == "identifier")
                    .map(|function| (node, text(function, source))),
            ),
            "identifier" if is_go_value_use(node, parent) => {
                references.push((node, text(node, source)));
            }
            "type_identifier"
                if parent.kind() != "qualified_type"
                    && parent.child_by_field_name("name") != Some(node)
                    && !receiver_declarations.contains(&node.id()) =>
            {
                references.push((node, text(node, source)));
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
        | "return_statement"
        | "send_statement"
        | "inc_statement"
        | "dec_statement"
        | "variadic_argument"
        | "expression_switch_statement"
        | "type_assertion_expression"
        | "type_conversion_expression" => parent.child_by_field_name("name") != Some(node),
        "array_type" => parent.child_by_field_name("length") == Some(node),
        "range_clause" => parent.child_by_field_name("right") == Some(node),
        "type_switch_statement" => parent.child_by_field_name("value") == Some(node),
        "literal_element" => !is_unproven_key(parent),
        "selector_expression" => parent.child_by_field_name("operand") == Some(node),
        // The condition of `for ready {}` is a plain child.
        "for_statement" => true,
        "if_statement" | "for_clause" => parent.child_by_field_name("condition") == Some(node),
        _ => false,
    }
}

/// `rate` in `config{rate: 3}` names a field. Only a literal written with a map
/// or array type has values as keys; any other key is not a proven use.
fn is_unproven_key(element: Node<'_>) -> bool {
    let Some(pair) = element
        .parent()
        .filter(|pair| pair.kind() == "keyed_element" && pair.named_child(0) == Some(element))
    else {
        return false;
    };
    !pair
        .parent()
        .and_then(|body| body.parent())
        .and_then(|literal| literal.child_by_field_name("type"))
        .is_some_and(|ty| {
            matches!(
                ty.kind(),
                "map_type" | "array_type" | "slice_type" | "implicit_length_array_type"
            )
        })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "go_symbols_tests.rs"]
mod tests;
