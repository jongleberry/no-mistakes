mod runtime_inputs;
mod static_imports;
pub(crate) use runtime_inputs::RuntimeInputs;
use std::collections::{BTreeSet, HashMap};
use tree_sitter::{Node, Tree};

pub(super) fn extract_csharp_member_refs(
    tree: &Tree,
    source: &str,
) -> (BTreeSet<(String, String)>, RuntimeInputs) {
    let mut bindings: HashMap<String, BTreeSet<String>> = HashMap::new();
    let mut static_usings: BTreeSet<String> = BTreeSet::new();
    let inputs = collect_bindings(tree.root_node(), source, &mut bindings, &mut static_usings);

    let mut refs = BTreeSet::new();
    collect_member_accesses(tree.root_node(), source, &bindings, &mut refs);
    static_imports::collect(tree, source, &static_usings, &mut refs);
    (refs, inputs)
}

fn collect_bindings(
    root: Node<'_>,
    source: &str,
    bindings: &mut HashMap<String, BTreeSet<String>>,
    static_usings: &mut BTreeSet<String>,
) -> RuntimeInputs {
    let mut inputs = RuntimeInputs::default();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "identifier" => inputs.observe(node, source),
            "variable_declaration" => record_var_decl(node, source, bindings),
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
            "using_directive" => record_static_using(node, source, static_usings),
            _ => {}
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            stack.push(child);
        }
    }
    inputs
}

fn record_var_decl(node: Node<'_>, source: &str, bindings: &mut HashMap<String, BTreeSet<String>>) {
    let explicit_type = node
        .child_by_field_name("type")
        .and_then(|n| extract_type_name(n, source));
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
        let ty = explicit_type
            .clone()
            .or_else(|| initializer_created_type(child, source));
        if let Some(ty) = ty {
            bindings.entry(name).or_default().insert(ty);
        }
    }
}

fn initializer_created_type(declarator: Node<'_>, source: &str) -> Option<String> {
    let mut cursor = declarator.walk();
    for child in declarator.named_children(&mut cursor) {
        if child.kind() == "object_creation_expression" {
            return child
                .child_by_field_name("type")
                .and_then(|n| extract_type_name(n, source));
        }
        if let Some(found) = initializer_created_type(child, source) {
            return Some(found);
        }
    }
    None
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

fn collect_member_accesses(
    root: Node<'_>,
    source: &str,
    bindings: &HashMap<String, BTreeSet<String>>,
    refs: &mut BTreeSet<(String, String)>,
) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "member_access_expression" {
            if let (Some(expr), Some(name_node)) = (
                node.child_by_field_name("expression"),
                node.child_by_field_name("name"),
            ) {
                let member = clean_ident(name_node, source);
                if !member.is_empty() {
                    for owner in resolve_receiver_types(expr, source, bindings) {
                        refs.insert((owner, member.clone()));
                    }
                }
            }
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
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
