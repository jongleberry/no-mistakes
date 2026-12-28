use super::ast::{call_target_name, child_of_kind};
use crate::fx::fx_map;
#[path = "elixir_aliases.rs"]
mod aliases;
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

// Branch macros accept both "do: body" and "[do: body]". An ordinary
// function can also receive a list with a do key as plain data.
fn keyword_branch(pair: Node<'_>, source: &str) -> bool {
    let Some(parent) = pair.parent().and_then(|keywords| keywords.parent()) else {
        return false;
    };
    let args = match parent.kind() {
        "arguments" => Some(parent),
        "list" => parent.parent().filter(|node| node.kind() == "arguments"),
        _ => None,
    };
    let target = args.and_then(|args| args.parent()?.child_by_field_name("target"));
    let name = target.map(|target| {
        let name = target.child_by_field_name("right").unwrap_or(target);
        &source[name.byte_range()]
    });
    matches!(
        name,
        Some(
            "if" | "unless"
                | "case"
                | "cond"
                | "with"
                | "for"
                | "try"
                | "receive"
                | "quote"
                | "defmodule"
                | "defprotocol"
                | "defimpl"
                | "def"
                | "defp"
                | "defmacro"
                | "defmacrop"
                | "test"
                | "describe"
                | "setup"
                | "setup_all"
        )
    ) && pair.child_by_field_name("key").is_some_and(|key| {
        matches!(
            source[key.byte_range()].trim(),
            "do:" | "else:" | "after:" | "rescue:" | "catch:"
        )
    })
}

// A generator can bind aliases before the do block. They reach later
// generators and the body, but neither an else clause nor the next expression.
fn generator_end(call: Node<'_>, source: &str) -> usize {
    if let Some(block) = child_of_kind(call, "do_block") {
        return child_of_kind(block, "else_block").map_or(call.end_byte(), |arm| arm.start_byte());
    }
    let keywords = child_of_kind(call, "arguments").and_then(|args| {
        child_of_kind(args, "keywords").or_else(|| {
            let options = args
                .named_children(&mut args.walk())
                .filter(|child| !child.is_extra())
                .last()?;
            child_of_kind(options, "keywords")
        })
    });
    if let Some(keywords) = keywords {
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
    mut visit_call: impl FnMut(Node<'_>),
) -> Vec<String> {
    let mut names = imports.to_vec();
    let mut prefixes = fx_map();
    let mut pending: Vec<_> = tree
        .map(|tree| (tree.root_node(), source.len()))
        .into_iter()
        .collect();
    while let Some((node, end)) = pending.pop() {
        match node.kind() {
            "call" if matches!(call_target_name(node, source), Some("alias" | "require")) => {
                aliases::directive(node, source, end, &mut prefixes, &mut names);
                continue;
            }
            "call" => visit_call(node),
            "alias" if is_module_use(node, source) => {
                names.push(aliases::expand(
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
            | "stab_clause" | "anonymous_function" => node.end_byte(),
            "pair" if keyword_branch(node, source) => node.end_byte(),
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
