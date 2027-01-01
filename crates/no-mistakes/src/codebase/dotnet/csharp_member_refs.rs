mod inferred;
mod initializer;
mod local;
mod retention;
mod static_imports;
use super::csharp_declarations::Visibility;
use std::collections::{BTreeSet, HashMap};
use tree_sitter::{Node, Tree};

pub(super) fn extract_csharp_member_refs(
    tree: &Tree,
    source: &str,
    visibility: &mut Visibility,
) -> BTreeSet<(String, String)> {
    let root = tree.root_node();
    let mut bindings = HashMap::<String, BTreeSet<String>>::new();
    let mut static_usings = BTreeSet::new();
    let mut accesses = Vec::new();
    let mut factories = inferred::Factories::default();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "member_access_expression" => accesses.push(node),
            "method_declaration" => factories.method(node, source, visibility),
            "variable_declaration" => {
                record_var_decl(node, source, &mut bindings, visibility, &mut factories);
            }
            "parameter" | "property_declaration" | "declaration_pattern" => {
                if let (Some(ty), Some(name)) = (
                    node.child_by_field_name("type")
                        .and_then(|n| extract_type_name(n, source)),
                    node.child_by_field_name("name")
                        .map(|n| clean_ident(n, source)),
                ) {
                    if !name.is_empty() {
                        bindings.entry(name).or_default().insert(ty);
                    }
                }
            }
            "using_directive" => record_static_using(node, source, &mut static_usings),
            _ => {}
        }
        if node.named_child_count() != 0 {
            let mut cursor = node.walk();
            stack.extend(node.named_children(&mut cursor));
        }
    }
    let mut refs = BTreeSet::new();
    for node in accesses {
        let (Some(expr), Some(name)) = (
            node.child_by_field_name("expression"),
            node.child_by_field_name("name"),
        ) else {
            continue;
        };
        let member = if name.kind() == "generic_name" {
            let Some(name) = extract_type_name(name, source) else {
                continue;
            };
            name
        } else {
            clean_ident(name, source)
        };
        if member.is_empty() {
            continue;
        }
        factories
            .constructions
            .retain(expr, source, &member, visibility);
        factories.record(expr, source, &member, visibility);
        for owner in resolve_receiver_types(expr, source, &bindings) {
            refs.insert((owner, member.clone()));
        }
    }
    static_imports::collect(tree, source, &static_usings, &mut refs);
    refs
}

fn record_var_decl<'a>(
    node: Node<'a>,
    source: &'a str,
    bindings: &mut HashMap<String, BTreeSet<String>>,
    visibility: &mut Visibility,
    factories: &mut inferred::Factories<'a>,
) {
    let explicit_type = node
        .child_by_field_name("type")
        .and_then(|n| extract_type_name(n, source).map(|ty| (n, ty)));
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() != "variable_declarator" {
            continue;
        }
        let Some(name_node) = child.child_by_field_name("name") else {
            continue;
        };
        let name = clean_ident(name_node, source);
        if name.is_empty() {
            continue;
        }
        if let Some((decl, ty)) = &explicit_type {
            factories.declaration(child, &source[name_node.byte_range()], *decl);
            inferred::field(node, &name, ty, visibility);
            bindings.entry(name).or_default().insert(ty.clone());
        } else {
            factories.constructions.bind(child, source, &name);
            let values = initializer::values(child, source);
            let mut candidates = values.candidates;
            candidates.extend(
                values
                    .types
                    .iter()
                    .cloned()
                    .map(initializer::Candidate::Branch),
            );
            factories.initializer(child, &source[name_node.byte_range()], candidates);
            if !values.types.is_empty() {
                bindings.entry(name).or_default().extend(values.types);
            }
        }
    }
}

fn record_static_using(node: Node<'_>, source: &str, static_usings: &mut BTreeSet<String>) {
    let mut cursor = node.walk();
    if !node.children(&mut cursor).any(|c| c.kind() == "static") {
        return;
    }
    let mut named_cursor = node.walk();
    for child in node.named_children(&mut named_cursor) {
        if let Some(ty) = extract_type_name(child, source) {
            static_usings.insert(ty);
        }
    }
}

fn resolve_receiver_types(
    expr: Node<'_>,
    source: &str,
    bindings: &HashMap<String, BTreeSet<String>>,
) -> Vec<String> {
    match expr.kind() {
        "this" | "this_expression" => super::csharp_declarations::enclosing_type_name(expr, source)
            .into_iter()
            .collect(),
        "identifier" => resolve_ident(&clean_ident(expr, source), bindings),
        "object_creation_expression" => expr
            .child_by_field_name("type")
            .and_then(|n| extract_type_name(n, source))
            .into_iter()
            .collect(),
        "member_access_expression" => expr
            .child_by_field_name("name")
            .map(|n| resolve_ident(&clean_ident(n, source), bindings))
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn resolve_ident(ident: &str, bindings: &HashMap<String, BTreeSet<String>>) -> Vec<String> {
    if let Some(types) = bindings.get(ident) {
        return types.iter().cloned().collect();
    }
    if ident.starts_with(|c: char| c.is_ascii_uppercase()) {
        return vec![ident.to_string()];
    }
    Vec::new()
}

fn extract_type_name(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "identifier" => {
            let ident = clean_ident(node, source);
            (ident != "var" && !ident.is_empty()).then_some(ident)
        }
        "generic_name" => {
            let mut cursor = node.walk();
            let found = node
                .named_children(&mut cursor)
                .find(|c| c.kind() == "identifier")
                .map(|c| clean_ident(c, source))
                .filter(|s| !s.is_empty());
            found
        }
        "nullable_type" => node
            .named_child(0)
            .and_then(|c| extract_type_name(c, source)),
        "qualified_name" => node
            .child_by_field_name("name")
            .and_then(|c| extract_type_name(c, source)),
        _ => None,
    }
}

fn clean_ident(node: Node<'_>, source: &str) -> String {
    source[node.byte_range()]
        .trim_start_matches('@')
        .to_string()
}
