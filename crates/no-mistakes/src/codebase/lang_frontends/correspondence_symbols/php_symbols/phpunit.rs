use super::{children, qualified, text, walk};
use crate::codebase::lang_frontends::facts::PhpClass;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

pub(super) fn class(
    node: Node<'_>,
    namespace: &str,
    source: &str,
    imports: &BTreeMap<String, String>,
) -> Option<PhpClass> {
    let name = qualified(namespace, text(node.child_by_field_name("name")?, source));
    let base = children(node).find(|n| n.kind() == "base_clause")?;
    let raw = text(children(base).next()?, source);
    let parent = resolve(raw, namespace, imports);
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
    let param_names: &[&str] = match text(call.child_by_field_name("name")?, source) {
        "getMockBuilder" => &["className"],
        "createMock" | "createStub" | "createPartialMock" => &["originalClassName", "type"],
        _ => return None,
    };
    if text(call.child_by_field_name("object")?, source) != "$this" {
        return None;
    }
    let arg = class_argument(call.child_by_field_name("arguments")?, param_names, source)?;
    let value = text(arg, source);
    let quote = match arg.kind() {
        "string" => '\'',
        "encapsed_string"
            if children(arg).all(|part| {
                part.kind() == "string_content"
                    || (part.kind() == "escape_sequence" && text(part, source) == r"\\")
            }) =>
        {
            '"'
        }
        _ => return None,
    };
    let raw = value
        .strip_prefix(quote)?
        .strip_suffix(quote)?
        .replace("\\\\", "\\");
    let class = raw.strip_prefix('\\').unwrap_or(&raw);
    class
        .split('\\')
        .all(|part| !part.is_empty() && part.chars().all(|c| c.is_alphanumeric() || c == '_'))
        .then(|| qualified("", class))
}

fn class_argument<'a>(args: Node<'a>, param_names: &[&str], source: &str) -> Option<Node<'a>> {
    let mut args = children(args).filter(|arg| arg.kind() == "argument");
    let first = args.next()?;
    let arg = if first.child_by_field_name("name").is_none() {
        first
    } else {
        std::iter::once(first).chain(args).find(|arg| {
            arg.child_by_field_name("name")
                .is_some_and(|name| param_names.contains(&text(name, source)))
        })?
    };
    let name = arg.child_by_field_name("name");
    children(arg).find(|child| Some(*child) != name && child.kind() != "reference_modifier")
}

fn resolve(raw: &str, namespace: &str, imports: &BTreeMap<String, String>) -> String {
    let (first, rest) = raw.split_once('\\').unwrap_or((raw, ""));
    if let Some(global) = raw.strip_prefix('\\') {
        qualified("", global)
    } else if let Some(prefix) = imports.get(&first.to_ascii_lowercase()) {
        if rest.is_empty() {
            prefix.clone()
        } else {
            qualified(prefix, rest)
        }
    } else {
        qualified(namespace, raw.trim_start_matches("namespace\\"))
    }
}

#[derive(Default)]
pub(crate) struct Classes {
    pub(crate) traits: BTreeMap<usize, String>,
    pub(crate) uses: Vec<(String, String)>,
    pub(crate) bases: BTreeMap<String, Option<String>>,
    pub(crate) names: BTreeMap<usize, String>,
    pub(crate) tests: BTreeSet<usize>,
}

pub(crate) fn phpunit_classes(root: Node<'_>, source: &str) -> Classes {
    let mut classes = Classes::default();
    super::each_namespace(root, source, |nodes, namespace| {
        let mut imports = BTreeMap::new();
        for &node in nodes {
            if node.kind() == "namespace_use_declaration" {
                super::imports(node, source, |alias, path| {
                    imports.insert(alias, path);
                });
                continue;
            }
            if !matches!(node.kind(), "class_declaration" | "trait_declaration") {
                continue;
            }
            let Some(name) = node.child_by_field_name("name") else {
                continue;
            };
            let name = qualified(namespace, text(name, source));
            let base = children(node)
                .find(|n| n.kind() == "base_clause")
                .and_then(|n| children(n).next())
                .map(|n| resolve(text(n, source), namespace, &imports));
            if node.kind() == "trait_declaration" {
                classes.traits.insert(node.start_byte(), name);
            } else {
                for part in node
                    .child_by_field_name("body")
                    .into_iter()
                    .flat_map(children)
                    .filter(|n| n.kind() == "use_declaration")
                    .flat_map(children)
                    .filter(|n| matches!(n.kind(), "name" | "qualified_name" | "relative_name"))
                {
                    classes.uses.push((
                        name.clone(),
                        resolve(text(part, source), namespace, &imports),
                    ));
                }
                classes.names.insert(node.start_byte(), name.clone());
                classes.bases.insert(name, base);
            }
            for method in node
                .child_by_field_name("body")
                .into_iter()
                .flat_map(children)
                .filter(|n| n.kind() == "method_declaration")
            {
                let Some(attrs) = method.child_by_field_name("attributes") else {
                    continue;
                };
                for attr in children(attrs)
                    .flat_map(children)
                    .filter(|n| n.kind() == "attribute")
                {
                    if children(attr).next().is_some_and(|n| {
                        resolve(text(n, source), namespace, &imports)
                            == "phpunit.framework.attributes.test"
                    }) {
                        classes.tests.insert(method.start_byte());
                    }
                }
            }
        }
    });
    classes
}
