use super::{children, parse, text, walk, SubjectSymbols};
use std::collections::BTreeSet;
use tree_sitter::Node;

pub(crate) fn php(source: &str) -> Option<SubjectSymbols> {
    let tree = parse(tree_sitter_php::LANGUAGE_PHP.into(), source)?;
    let mut symbols = SubjectSymbols::default();
    let mut namespace = String::new();
    let mut statements = Vec::new();
    for node in children(tree.root_node()) {
        if node.kind() != "namespace_definition" {
            statements.push(node);
            continue;
        }
        collect_namespace(&statements, &namespace, source, &mut symbols);
        statements.clear();
        let name = node
            .child_by_field_name("name")
            .and_then(|name| text(name, source))
            .unwrap_or("")
            .replace('\\', ".");
        if let Some(body) = node.child_by_field_name("body") {
            collect_namespace(
                &children(body).collect::<Vec<_>>(),
                &name,
                source,
                &mut symbols,
            );
            namespace.clear();
        } else {
            namespace = name;
        }
    }
    collect_namespace(&statements, &namespace, source, &mut symbols);
    Some(symbols)
}

fn collect_namespace(
    nodes: &[Node<'_>],
    namespace: &str,
    source: &str,
    symbols: &mut SubjectSymbols,
) {
    let mut imported = BTreeSet::new();
    for declaration in nodes
        .iter()
        .filter(|node| node.kind() == "namespace_use_declaration")
    {
        if declaration.child_by_field_name("type").is_some() {
            continue;
        }
        walk(*declaration, |node| {
            if node.kind() != "namespace_use_clause" || node.child_by_field_name("type").is_some() {
                return;
            }
            let name = node
                .child_by_field_name("alias")
                .or_else(|| children(node).next());
            if let Some(name) = name
                .and_then(|name| text(name, source))
                .and_then(|name| name.rsplit('\\').next())
            {
                imported.insert(name.to_ascii_lowercase());
            }
        });
    }
    for &node in nodes {
        if matches!(
            node.kind(),
            "class_declaration"
                | "interface_declaration"
                | "trait_declaration"
                | "enum_declaration"
        ) {
            if let Some(name) = node
                .child_by_field_name("name")
                .and_then(|name| text(name, source))
            {
                symbols.declarations.insert(qualified(namespace, name));
            }
        }
        walk(node, |node| {
            let names: Vec<_> = match node.kind() {
                "object_creation_expression"
                | "class_constant_access_expression"
                | "scoped_call_expression"
                | "scoped_property_access_expression" => children(node).take(1).collect(),
                "base_clause" | "class_interface_clause" => children(node).collect(),
                _ => return,
            };
            for name in names {
                let Some(value) = text(name, source) else {
                    continue;
                };
                let reference = match name.kind() {
                    "name" if !imported.contains(&value.to_ascii_lowercase()) => {
                        Some(qualified(namespace, value))
                    }
                    "qualified_name" | "relative_name" => {
                        resolve_qualified(namespace, value, &imported)
                    }
                    _ => None,
                };
                symbols.references.extend(reference);
            }
        });
    }
}

fn resolve_qualified(namespace: &str, value: &str, imported: &BTreeSet<String>) -> Option<String> {
    if let Some(full) = value.strip_prefix('\\') {
        return Some(full.replace('\\', ".").to_ascii_lowercase());
    }
    let relative = value.strip_prefix("namespace\\").unwrap_or(value);
    let first = relative.split('\\').next().unwrap_or(relative);
    if relative.len() == value.len() && imported.contains(&first.to_ascii_lowercase()) {
        return None;
    }
    Some(qualified(namespace, relative))
}

fn qualified(namespace: &str, name: &str) -> String {
    let name = name.replace('\\', ".");
    if namespace.is_empty() {
        name.to_ascii_lowercase()
    } else {
        format!("{namespace}.{name}").to_ascii_lowercase()
    }
}
