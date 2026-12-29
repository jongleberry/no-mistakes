use super::{children, parsed, text, walk, SubjectSymbols};
use std::collections::BTreeMap;
use tree_sitter::Node;

mod events;
mod laravel;
mod phpunit;
pub use phpunit::phpunit_classes;

pub(crate) fn php(source: &str) -> Option<SubjectSymbols> {
    parsed(tree_sitter_php::LANGUAGE_PHP.into(), source, |root| {
        Some(php_symbols(root, source))
    })
}

fn php_symbols(root: Node<'_>, source: &str) -> SubjectSymbols {
    let mut symbols = SubjectSymbols::default();
    each_namespace(root, source, |nodes, namespace| {
        collect_namespace(nodes, namespace, source, &mut symbols);
    });
    symbols
}

fn each_namespace(root: Node<'_>, source: &str, mut visit: impl FnMut(&[Node<'_>], &str)) {
    let mut namespace = String::new();
    let mut statements = Vec::new();
    for node in children(root) {
        if node.kind() != "namespace_definition" {
            statements.push(node);
            continue;
        }
        visit(&statements, &namespace);
        statements.clear();
        let name = node
            .child_by_field_name("name")
            .map_or("", |name| text(name, source))
            .replace('\\', ".");
        if let Some(body) = node.child_by_field_name("body") {
            visit(&children(body).collect::<Vec<_>>(), &name);
            namespace.clear();
        } else {
            namespace = name;
        }
    }
    visit(&statements, &namespace);
}

fn collect_namespace(
    nodes: &[Node<'_>],
    namespace: &str,
    source: &str,
    symbols: &mut SubjectSymbols,
) {
    let mut events = events::Events::default();
    let mut imported = BTreeMap::new();
    for &node in nodes {
        if node.kind() == "namespace_use_declaration" {
            imports(node, source, |alias, full| {
                symbols.php_imports.insert(full.to_ascii_lowercase());
                imported.insert(alias, full);
            });
            continue;
        }
        if node.kind() == "class_declaration" {
            laravel::record(node, namespace, source, &imported, symbols);
            if let Some(class) = phpunit::class(node, namespace, source, &imported) {
                symbols.php_classes.push(class);
            }
        }
        walk(node, |node| {
            if node.kind() == "scoped_call_expression" {
                symbols
                    .laravel_dispatches
                    .extend(laravel::dispatch(node, source, namespace, &imported));
            }
            events.record(node, source, namespace, &imported);
            if matches!(
                node.kind(),
                "class_declaration"
                    | "interface_declaration"
                    | "trait_declaration"
                    | "enum_declaration"
            ) {
                if let Some(name) = node.child_by_field_name("name") {
                    symbols
                        .declarations
                        .insert(qualified(namespace, text(name, source)));
                }
            }
            if node.kind() == "use_declaration" {
                for part in children(node) {
                    let value = text(part, source);
                    if !matches!(part.kind(), "name" | "qualified_name" | "relative_name") {
                        continue;
                    }
                    let target = resolve_class(namespace, value, &imported);
                    symbols.php_imports.insert(target);
                }
            }
            let names: Vec<_> = match node.kind() {
                "object_creation_expression"
                | "class_constant_access_expression"
                | "scoped_call_expression"
                | "scoped_property_access_expression" => children(node).take(1).collect(),
                "base_clause" | "class_interface_clause" | "use_declaration" | "named_type" => {
                    children(node).collect()
                }
                "binary_expression"
                    if node
                        .child_by_field_name("operator")
                        .is_some_and(|operator| operator.kind() == "instanceof") =>
                {
                    node.child_by_field_name("right").into_iter().collect()
                }
                _ => return,
            };
            for name in names {
                let value = text(name, source);
                let reference = match name.kind() {
                    "name" if !imported.contains_key(&value.to_ascii_lowercase()) => {
                        Some(qualified(namespace, value))
                    }
                    "qualified_name" | "relative_name" => {
                        Some(resolve_class(namespace, value, &imported))
                    }
                    _ => None,
                };
                symbols.references.extend(reference);
            }
        });
    }
    symbols.php_dispatches.extend(events.jobs());
}

fn resolve_class(namespace: &str, value: &str, imported: &BTreeMap<String, String>) -> String {
    class_spelling(namespace, value, imported).to_ascii_lowercase()
}

fn class_spelling(namespace: &str, value: &str, imported: &BTreeMap<String, String>) -> String {
    if let Some(full) = value.strip_prefix('\\') {
        return spelling("", full);
    }
    let Some((first, rest)) = value.split_once('\\') else {
        return imported
            .get(&value.to_ascii_lowercase())
            .cloned()
            .unwrap_or_else(|| spelling(namespace, value));
    };
    if first.eq_ignore_ascii_case("namespace") {
        return spelling(namespace, rest);
    }
    if let Some(prefix) = imported.get(&first.to_ascii_lowercase()) {
        return spelling(prefix, rest);
    }
    spelling(namespace, value)
}

fn qualified(namespace: &str, name: &str) -> String {
    spelling(namespace, name).to_ascii_lowercase()
}

fn spelling(namespace: &str, name: &str) -> String {
    let namespace = namespace.replace('\\', ".");
    let name = name.replace('\\', ".");
    if namespace.is_empty() {
        name
    } else {
        format!("{namespace}.{name}")
    }
}

fn imports(node: Node<'_>, source: &str, mut visit: impl FnMut(String, String)) {
    if node.child_by_field_name("type").is_some() {
        return;
    }
    let declaration = node;
    walk(declaration, |node| {
        if node.kind() != "namespace_use_clause" || node.child_by_field_name("type").is_some() {
            return;
        }
        let Some(target) = children(node).next() else {
            return;
        };
        let path = text(target, source).trim_start_matches('\\');
        let alias = node.child_by_field_name("alias").map_or_else(
            || path.rsplit('\\').next().unwrap_or(path),
            |alias| text(alias, source),
        );
        let prefix = children(declaration)
            .find(|part| part.kind() == "namespace_name")
            .map_or("", |part| text(part, source).trim_start_matches('\\'));
        let full = spelling(prefix, path);
        visit(alias.to_ascii_lowercase(), full);
    });
}
