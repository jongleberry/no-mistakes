use super::ast::{call_target_name, child_of_kind};
use crate::fx::{fx_map, FxHashMap};
use tree_sitter::{Node, Tree};

// A module is also a value (for example, apply(Shop.Price, :of, [1])).
// Skip declaration names and the static suffix of a computed module.
fn is_module_use(node: Node<'_>, source: &str) -> bool {
    node.parent().is_some_and(|parent| match parent.kind() {
        "dot" => {
            parent.child_by_field_name("left") == Some(node)
                && parent.parent().is_some_and(|call| call.kind() == "call")
        }
        "arguments" => {
            parent
                .parent()
                .and_then(|call| call_target_name(call, source))
                != Some("defmodule")
        }
        _ => true,
    })
}

// A binding is visible after the directive until the containing block ends.
// Keep a stack per name so a nested alias does not leak into the next test.
type Prefixes = FxHashMap<String, Vec<(usize, String)>>;

fn bind(path: String, renamed: Option<&str>, end: usize, prefixes: &mut Prefixes) {
    let short = renamed.unwrap_or_else(|| path.rsplit('.').next().unwrap_or(&path));
    let short = short.strip_prefix("Elixir.").unwrap_or(short);
    prefixes
        .entry(short.to_owned())
        .or_default()
        .push((end, path));
}

fn bind_group(group: Node<'_>, source: &str, end: usize, prefixes: &mut Prefixes) {
    let (Some(base), Some(members)) = (
        group.child_by_field_name("left"),
        group.child_by_field_name("right"),
    ) else {
        return;
    };
    if base.kind() != "alias" || members.kind() != "tuple" || group.has_error() {
        return;
    }
    // Evaluate the base once, before a group member can shadow it.
    let base = expand(&source[base.byte_range()], base.start_byte(), prefixes);
    for member in members.named_children(&mut members.walk()) {
        if member.kind() == "alias" {
            let suffix: String = source[member.byte_range()].split_whitespace().collect();
            bind(format!("{base}.{suffix}"), None, end, prefixes);
        }
    }
}

fn bind_prefix(call: Node<'_>, source: &str, end: usize, prefixes: &mut Prefixes) {
    let Some(args) = child_of_kind(call, "arguments") else {
        return;
    };
    if let Some(group) = child_of_kind(args, "dot") {
        return bind_group(group, source, end, prefixes);
    }
    let Some(module) = child_of_kind(args, "alias") else {
        return;
    };
    let path = expand(&source[module.byte_range()], module.start_byte(), prefixes);
    let renamed = child_of_kind(args, "keywords").and_then(|keywords| {
        let mut cursor = keywords.walk();
        let mut pairs = keywords.named_children(&mut cursor);
        pairs.find_map(|pair| {
            let key = pair.child_by_field_name("key")?;
            let value = pair.child_by_field_name("value")?;
            (source[key.byte_range()].trim() == "as:" && value.kind() == "alias").then(|| {
                source[value.byte_range()]
                    .split_whitespace()
                    .collect::<String>()
            })
        })
    });
    bind(path, renamed.as_deref(), end, prefixes);
}

fn expand(name: &str, position: usize, prefixes: &mut Prefixes) -> String {
    let name: String = name.split_whitespace().collect();
    // An explicit Elixir root bypasses any local alias for the first segment.
    if let Some(absolute) = name.strip_prefix("Elixir.") {
        return absolute.to_owned();
    }
    let head = name.split('.').next().unwrap_or(&name);
    if let Some(bindings) = prefixes.get_mut(head) {
        while bindings.last().is_some_and(|(end, _)| *end <= position) {
            bindings.pop();
        }
        if let Some((_, path)) = bindings.last() {
            return format!("{path}{}", &name[head.len()..]);
        }
    }
    name
}

// A generator can bind aliases before the do block. They reach later
// generators and the body, but neither an else clause nor the next expression.
fn generator_end(call: Node<'_>, source: &str) -> usize {
    if let Some(block) = child_of_kind(call, "do_block") {
        return child_of_kind(block, "else_block").map_or(call.end_byte(), |arm| arm.start_byte());
    }
    if let Some(keywords) =
        child_of_kind(call, "arguments").and_then(|args| child_of_kind(args, "keywords"))
    {
        for pair in keywords.named_children(&mut keywords.walk()) {
            if pair
                .child_by_field_name("key")
                .is_some_and(|key| source[key.byte_range()].trim() == "else:")
            {
                return pair.start_byte();
            }
        }
    }
    call.end_byte()
}

pub(super) fn module_references(
    source: &str,
    tree: Option<&Tree>,
    imports: &[String],
) -> Vec<String> {
    let mut names = imports.to_vec();
    let mut prefixes = fx_map();
    let mut pending: Vec<_> = tree
        .map(|tree| (tree.root_node(), source.len()))
        .into_iter()
        .collect();
    while let Some((node, end)) = pending.pop() {
        match node.kind() {
            "call" if call_target_name(node, source) == Some("alias") => {
                bind_prefix(node, source, end, &mut prefixes);
                continue;
            }
            "alias" if is_module_use(node, source) => {
                names.push(expand(
                    &source[node.byte_range()],
                    node.start_byte(),
                    &mut prefixes,
                ));
            }
            _ => {}
        }
        // Parentheses group expressions without introducing a scope. A
        // directive lasts to the end of its enclosing branch or clause.
        let end = match node.kind() {
            "call" if matches!(call_target_name(node, source), Some("for" | "with")) => {
                generator_end(node, source)
            }
            "do_block" | "else_block" | "rescue_block" | "catch_block" | "after_block"
            | "stab_clause" | "anonymous_function" | "pair" => node.end_byte(),
            _ => end,
        };
        let start = pending.len();
        pending.extend(
            node.named_children(&mut node.walk())
                .map(|child| (child, end)),
        );
        pending[start..].reverse();
        // Elixir nests sibling branches inside do_block. While queuing the
        // children last-to-first, end the preceding arm at the next branch.
        if node.kind() == "do_block" {
            let mut boundary = node.end_byte();
            for (child, until) in &mut pending[start..] {
                *until = boundary;
                if matches!(
                    child.kind(),
                    "else_block" | "rescue_block" | "catch_block" | "after_block"
                ) {
                    boundary = child.start_byte();
                }
            }
        }
    }
    names.sort();
    names.dedup();
    names
}
