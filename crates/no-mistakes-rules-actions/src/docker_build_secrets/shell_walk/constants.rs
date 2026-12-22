use super::unquote;
use std::collections::BTreeMap;
use tree_sitter::Node;

// A variable is usable only in the straight-line prefix of the script.
// Stop at commands with unknown side effects (including read, eval, source,
// functions and compound statements). Count even later writes for uniqueness.
pub(in super::super) fn directory(root: Node<'_>, script: &str) -> Option<(usize, String)> {
    if !script.contains("cd") || !script.contains('$') {
        return None;
    }
    let mut values = BTreeMap::new();
    for node in root.named_children(&mut root.walk()) {
        if node.kind() == "comment" {
            continue;
        }
        if node.next_sibling().is_some_and(|next| next.kind() == "&") {
            return None;
        }
        if let Some((key, value)) = literal(node, script) {
            values.insert(key, value);
            continue;
        }
        if matches!(
            &script[node.byte_range()],
            "set -e" | "set -eu" | "set -euo pipefail"
        ) {
            continue;
        }
        let command = first_command(node, script, &mut values)?;
        let name = command.child_by_field_name("name")?;
        if &script[name.byte_range()] != "cd" {
            return None;
        }
        let mut cursor = command.walk();
        let mut args = command.children_by_field_name("argument", &mut cursor);
        let mut arg = args.next()?;
        if &script[arg.byte_range()] == "--" {
            arg = args.next()?;
        }
        if args.next().is_some() {
            return None;
        }
        let key = reference(&script[arg.byte_range()])?;
        let value = values.get(key)?;
        if unique(root, script, key) {
            return Some((command.start_byte(), (*value).to_owned()));
        }
        break;
    }
    None
}

// Follow only the successful left operands in an AND chain.
fn first_command<'a, 'b>(
    mut node: Node<'a>,
    script: &'b str,
    values: &mut BTreeMap<&'b str, &'b str>,
) -> Option<Node<'a>> {
    let mut right = Vec::new();
    while node.kind() == "list" && node.child(1)?.kind() == "&&" {
        right.push(node.child(2)?);
        node = node.child(0)?;
    }
    while let Some((key, value)) = literal(node, script) {
        values.insert(key, value);
        node = right.pop()?;
    }
    (node.kind() == "command").then_some(node)
}

fn unique(root: Node<'_>, script: &str, key: &str) -> bool {
    let mut seen = false;
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "variable_assignment"
            && node
                .child_by_field_name("name")
                .is_some_and(|name| &script[name.byte_range()] == key)
        {
            if seen {
                return false;
            }
            seen = true;
        }
        stack.extend(node.named_children(&mut node.walk()));
    }
    seen
}

pub(super) fn target<'a>(
    directory: &'a Option<(usize, String)>,
    node: Node<'_>,
    raw: &'a str,
) -> &'a str {
    directory
        .as_ref()
        .filter(|(at, _)| *at == node.start_byte())
        .map_or(raw, |(_, value)| value)
}

fn literal<'a>(node: Node<'_>, script: &'a str) -> Option<(&'a str, &'a str)> {
    if node.kind() != "variable_assignment" {
        return None;
    }
    let name = node.child_by_field_name("name")?;
    let value = node.child_by_field_name("value")?;
    let key = &script[name.byte_range()];
    let raw = &script[value.byte_range()];
    let path = unquote(raw);
    if name.kind() != "variable_name"
        || &script[name.end_byte()..value.start_byte()] != "="
        || path.starts_with('-')
        || path.is_empty()
        || !path
            .chars()
            .all(|c| c.is_alphanumeric() || "._-/ ".contains(c))
    {
        return None;
    }
    Some((key, path))
}

fn reference(raw: &str) -> Option<&str> {
    let expansion = raw
        .strip_prefix('"')?
        .strip_suffix('"')?
        .strip_prefix('$')?;
    Some(
        expansion
            .strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .unwrap_or(expansion),
    )
}
