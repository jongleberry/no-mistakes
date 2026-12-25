use super::constants::is_static;
use super::written::call_arguments;
use std::ops::Range;
use tree_sitter::{Node, Tree};

/// Whether the list at `range` holds only literal names, and dependencies and
/// plugins whose name and package are literals.
pub(super) fn has_static_bindings(tree: &Tree, source: &str, range: Range<usize>) -> bool {
    let list = tree
        .root_node()
        .descendant_for_byte_range(range.start, range.end);
    list.is_some_and(|list| {
        let mut cursor = list.walk();
        let mut items = list.named_children(&mut cursor);
        list.kind() == "array_literal"
            && !list.has_error()
            && items.all(|item| item.is_extra() || is_static_binding(item, source))
    })
}

fn is_static_binding(item: Node<'_>, source: &str) -> bool {
    is_static(item, source) || is_static_call(item, source).unwrap_or(false)
}

fn is_static_call(call: Node<'_>, source: &str) -> Option<bool> {
    let callee = call.named_child(0)?;
    let kind = source[callee.byte_range()].strip_prefix('.')?;
    let arguments = call_arguments(callee, call, source, |name| {
        name == kind && ["target", "product", "byName", "plugin"].contains(&name)
    })?;
    let is_literal = |wanted| {
        let mut arguments = arguments.iter();
        let (_, value) = arguments.find(|(label, _)| *label == wanted)?;
        Some(is_static(*value, source))
    };
    Some(is_literal("name")? && is_literal("package").unwrap_or(kind != "product"))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
