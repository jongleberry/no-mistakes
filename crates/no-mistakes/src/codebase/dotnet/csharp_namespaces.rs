use tree_sitter::{Node, Tree};

pub(super) struct CSharpNamespaceFacts {
    pub namespaces: Vec<String>,
    pub usings: Vec<String>,
    pub global_usings: Vec<String>,
}

/// Extracts all declared namespaces (file-scoped, multiple block, and nested)
/// plus local and `global using` directives directly from the parsed C# AST.
pub(super) fn extract(tree: &Tree, source: &str) -> CSharpNamespaceFacts {
    let mut namespaces = Vec::new();
    let mut usings = Vec::new();
    let mut global_usings = Vec::new();
    let mut scope: Vec<String> = Vec::new();
    walk(
        tree.root_node(),
        source,
        &mut scope,
        &mut namespaces,
        &mut usings,
        &mut global_usings,
    );
    sort_dedup(&mut namespaces);
    sort_dedup(&mut usings);
    sort_dedup(&mut global_usings);
    CSharpNamespaceFacts {
        namespaces,
        usings,
        global_usings,
    }
}

fn walk(
    node: Node<'_>,
    source: &str,
    scope: &mut Vec<String>,
    namespaces: &mut Vec<String>,
    usings: &mut Vec<String>,
    global_usings: &mut Vec<String>,
) {
    match node.kind() {
        "file_scoped_namespace_declaration" => {
            if let Some(name) = qualified_name(node.child_by_field_name("name"), source) {
                namespaces.push(name);
            }
            walk_children(node, source, scope, namespaces, usings, global_usings);
        }
        "namespace_declaration" => {
            let pushed = qualified_name(node.child_by_field_name("name"), source);
            if let Some(name) = pushed.as_deref() {
                let full = if scope.is_empty() {
                    name.to_string()
                } else {
                    format!("{}.{name}", scope.join("."))
                };
                namespaces.push(full);
                scope.push(name.to_string());
            }
            walk_children(node, source, scope, namespaces, usings, global_usings);
            if pushed.is_some() {
                scope.pop();
            }
        }
        "using_directive" => {
            if let Some((target, is_global)) = using_target(node, source) {
                usings.push(target.clone());
                if is_global {
                    global_usings.push(target);
                }
            }
        }
        _ => walk_children(node, source, scope, namespaces, usings, global_usings),
    }
}

fn walk_children(
    node: Node<'_>,
    source: &str,
    scope: &mut Vec<String>,
    namespaces: &mut Vec<String>,
    usings: &mut Vec<String>,
    global_usings: &mut Vec<String>,
) {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk(child, source, scope, namespaces, usings, global_usings);
    }
}

fn using_target(node: Node<'_>, source: &str) -> Option<(String, bool)> {
    let mut cursor = node.walk();
    let is_global = node
        .children(&mut cursor)
        .any(|child| child.kind() == "global");
    let mut named_cursor = node.walk();
    let target_node = node
        .named_children(&mut named_cursor)
        .filter(|child| !child.is_extra())
        .last()?;
    let target = qualified_name(Some(target_node), source)?;
    Some((target, is_global))
}

pub(super) fn qualified_name(node: Option<Node<'_>>, source: &str) -> Option<String> {
    let node = node?;
    let mut parts = String::new();
    let mut stack = vec![node];
    while let Some(part) = stack.pop() {
        if part.is_extra() {
            continue;
        }
        if part.child_count() == 0 {
            let text = source.get(part.byte_range())?;
            parts.push_str(text.strip_prefix('@').unwrap_or(text));
        } else {
            stack.extend((0..part.child_count()).rev().filter_map(|i| part.child(i)));
        }
    }
    let cleaned = parts
        .strip_prefix("global::")
        .unwrap_or(&parts)
        .replace("::", ".");
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.to_string())
}

fn sort_dedup(values: &mut Vec<String>) {
    values.sort();
    values.dedup();
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "csharp_namespaces_tests.rs"]
mod tests;
