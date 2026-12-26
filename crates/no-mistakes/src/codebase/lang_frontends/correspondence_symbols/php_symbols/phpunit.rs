use super::{children, qualified, text, walk, SubjectSymbols};
use crate::codebase::lang_frontends::facts::PhpClass;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

/// Record literal targets separately until the receiver's ancestry is known.
pub(super) fn collect(
    nodes: &[Node<'_>],
    namespace: &str,
    source: &str,
    symbols: &mut SubjectSymbols,
) {
    let mut imports = BTreeMap::new();
    for &node in nodes {
        match node.kind() {
            "namespace_use_declaration" if node.child_by_field_name("type").is_none() => {
                let prefix = children(node)
                    .find(|n| n.kind() == "namespace_name")
                    .map_or("", |n| text(n, source).trim_start_matches('\\'));
                walk(node, |part| {
                    if part.kind() == "namespace_use_clause"
                        && part.child_by_field_name("type").is_none()
                    {
                        if let Some(target) = children(part).next() {
                            let full = text(target, source).trim_start_matches('\\');
                            let name = part.child_by_field_name("alias").map_or_else(
                                || full.rsplit('\\').next().unwrap_or(full),
                                |alias| text(alias, source),
                            );
                            imports.insert(name.to_ascii_lowercase(), qualified(prefix, full));
                        }
                    }
                });
            }
            "class_declaration" => {
                if let Some(class) = class(node, namespace, source, &imports) {
                    symbols.php_classes.push(class);
                }
            }
            _ => {}
        }
    }
}

fn class(
    node: Node<'_>,
    namespace: &str,
    source: &str,
    imports: &BTreeMap<String, String>,
) -> Option<PhpClass> {
    let name = qualified(namespace, text(node.child_by_field_name("name")?, source));
    let base = children(node).find(|n| n.kind() == "base_clause")?;
    let raw = text(children(base).next()?, source);
    let (first, rest) = raw.split_once('\\').unwrap_or((raw, ""));
    let parent = if let Some(global) = raw.strip_prefix('\\') {
        qualified("", global)
    } else if let Some(prefix) = imports.get(&first.to_ascii_lowercase()) {
        if rest.is_empty() {
            prefix.clone()
        } else {
            qualified(prefix, rest)
        }
    } else {
        qualified(namespace, raw.trim_start_matches("namespace\\"))
    };
    let mut mocks = BTreeSet::new();
    walk(node, |call| {
        if call.kind() != "member_call_expression" {
            return;
        }
        let owner = std::iter::successors(call.parent(), |n| n.parent())
            .find(|n| matches!(n.kind(), "class_declaration" | "anonymous_class"));
        if owner == Some(node) {
            mocks.extend(mock_target(call, source));
        }
    });
    Some(PhpClass {
        name,
        parent,
        mocks,
    })
}

fn mock_target(call: Node<'_>, source: &str) -> Option<String> {
    let method = text(call.child_by_field_name("name")?, source);
    if !matches!(
        method,
        "getMockBuilder" | "createMock" | "createStub" | "createPartialMock"
    ) || text(call.child_by_field_name("object")?, source) != "$this"
    {
        return None;
    }
    let arg = children(call.child_by_field_name("arguments")?).next()?;
    let value = text(children(arg).next()?, source);
    let raw = value
        .strip_prefix('\'')?
        .strip_suffix('\'')?
        .replace("\\\\", "\\");
    let class = raw.strip_prefix('\\').unwrap_or(&raw);
    class
        .split('\\')
        .all(|part| !part.is_empty() && part.chars().all(|c| c.is_alphanumeric() || c == '_'))
        .then(|| qualified("", class))
}
