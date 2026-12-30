use super::{ancestors, children, text, walk, SubjectSymbols};
#[path = "go_scopes.rs"]
mod scopes;
use scopes::{
    bind, bind_identifiers, binding_start, declares_range_variables, is_signature_only_parameter,
    local_go_scope, receiver_type_parameters, Bindings,
};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Tree};

/// The package-level declarations and uses of a Go file, from the tree the
/// caller parsed.
pub(crate) fn go_names(tree: &Tree, source: &str) -> Option<SubjectSymbols> {
    let root = tree.root_node();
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
    let mut functions = Vec::new();
    let mut selectors = Vec::new();
    let mut possible_keys = Vec::new();
    walk(root, |node| {
        let Some(parent) = node.parent() else { return };
        match node.kind() {
            "import_spec" => {
                if let Some(path) = node.child_by_field_name("path") {
                    let path = text(path, source).trim_matches(['"', '`']);
                    let alias = node
                        .child_by_field_name("name")
                        .map(|name| text(name, source).to_owned());
                    symbols
                        .go_import_aliases
                        .entry(path.to_owned())
                        .or_default()
                        .insert(alias);
                }
            }
            "selector_expression" | "qualified_type" => {
                if let Some(pair) = selector(node, source) {
                    selectors.push(pair);
                }
            }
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
                        if node.kind() == "function_declaration" {
                            functions.push((node, name));
                        }
                        symbols.declarations.insert(name.to_owned());
                    }
                }
            }
            "field_identifier" => {
                symbols.go_fields.insert(text(node, source).to_owned());
            }
            "method_declaration" => {
                let from = node
                    .child_by_field_name("name")
                    .map_or(node.start_byte(), |name| {
                        symbols.go_methods.insert(text(name, source).to_owned());
                        name.end_byte()
                    });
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
            "identifier" if parent.kind() == "literal_element" => {
                // The preceding arm already accepted proven value uses.
                possible_keys.push((node, text(node, source)));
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
    // The walk can encounter a function before its testing import.
    for (node, name) in functions {
        if super::super::go_testing::runner_function(node, name, source, &symbols) {
            symbols.go_tests.insert(name.to_owned());
        }
    }
    let visible = |node, name: &str| {
        name != "_"
            && !ancestors(node).any(|scope| {
                bindings
                    .get(&scope.id())
                    .and_then(|names| names.get(name))
                    .is_some_and(|from| *from <= node.start_byte())
            })
    };
    for (node, qualifier, name) in selectors {
        if visible(node, qualifier) {
            symbols
                .go_selectors
                .entry(qualifier.to_owned())
                .or_default()
                .insert(name.to_owned());
        }
    }
    for (node, name) in possible_keys {
        if visible(node, name) {
            symbols.go_possible_keys.insert(name.to_owned());
        }
    }
    for (node, name) in references {
        if visible(node, name) {
            symbols.references.insert(name.to_owned());
        }
    }
    Some(symbols)
}

fn selector<'t, 's>(node: Node<'t>, source: &'s str) -> Option<(Node<'t>, &'s str, &'s str)> {
    let (receiver, field) = if node.kind() == "qualified_type" {
        ("package", "name")
    } else {
        ("operand", "field")
    };
    let qualifier = node.child_by_field_name(receiver)?;
    if !matches!(qualifier.kind(), "identifier" | "package_identifier") {
        return None;
    }
    Some((
        node,
        text(qualifier, source),
        text(node.child_by_field_name(field)?, source),
    ))
}

include!("go_value_use.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "go_symbols_tests.rs"]
mod tests;
