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
