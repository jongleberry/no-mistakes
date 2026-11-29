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
            if !matches!(
                node.kind(),
                "object_creation_expression"
                    | "class_constant_access_expression"
                    | "scoped_call_expression"
            ) {
                return;
            }
            let name = children(node).next().filter(|name| name.kind() == "name");
            if let Some(name) = name.and_then(|name| text(name, source)) {
                if !imported.contains(&name.to_ascii_lowercase()) {
                    symbols.references.insert(qualified(namespace, name));
                }
            }
        });
    }
}

fn qualified(namespace: &str, name: &str) -> String {
    if namespace.is_empty() {
        name.to_ascii_lowercase()
    } else {
        format!("{namespace}.{name}").to_ascii_lowercase()
    }
}
