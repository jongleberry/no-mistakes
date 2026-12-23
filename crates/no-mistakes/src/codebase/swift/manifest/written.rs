use super::constants::{static_text, Constants};
use super::parser::TARGET_KINDS;
use crate::codebase::swift::source::parse_tree;
use tree_sitter::Node;

/// Whether an expression is only a list of targets whose names, paths and
/// dependencies are literals. Any other form can add targets or dependencies.
pub(super) fn is_written_out(expression: &str) -> bool {
    let tree = parse_tree(expression);
    let root = tree.root_node();
    !root.has_error()
        && root.named_child_count() == 1
        && root
            .named_child(0)
            .is_some_and(|node| is_list(node, expression, is_target))
}

fn is_list(node: Node<'_>, source: &str, is_item: fn(Node<'_>, &str) -> bool) -> bool {
    let part = |field| {
        node.child_by_field_name(field)
            .is_some_and(|part| is_list(part, source, is_item))
    };
    match node.kind() {
        "array_literal" => {
            let mut cursor = node.walk();
            let mut items = node.named_children(&mut cursor);
            items.all(|item| item.is_extra() || is_list(item, source, is_item))
        }
        "additive_expression" => part("lhs") && part("rhs"),
        _ => is_item(node, source),
    }
}

fn is_target(node: Node<'_>, source: &str) -> bool {
    let Some(arguments) = call_arguments(node, source, |name| {
        TARGET_KINDS.iter().any(|kind| kind.name == name)
    }) else {
        return false;
    };
    let mut is_named = false;
    for (label, value) in arguments {
        let is_read = match label {
            "name" => {
                is_named = true;
                is_literal(value, source)
            }
            "path" => value.kind() == "nil_literal" || is_literal(value, source),
            "dependencies" => is_list(value, source, is_dependency),
            _ => true,
        };
        if !is_read {
            return false;
        }
    }
    is_named
}

fn is_dependency(node: Node<'_>, source: &str) -> bool {
    let is_kind = |name: &str| ["target", "product", "byName"].contains(&name);
    is_literal(node, source)
        || call_arguments(node, source, is_kind).is_some_and(|arguments| {
            let mut arguments = arguments.into_iter();
            arguments.any(|(label, value)| label == "name" && is_literal(value, source))
        })
}

fn is_literal(node: Node<'_>, source: &str) -> bool {
    static_text(node, source, &Constants::new()).is_some()
}

/// Labels and values of a call of `.kind(...)` or `Target.kind(...)`.
fn call_arguments<'t, 's>(
    call: Node<'t>,
    source: &'s str,
    is_kind: impl Fn(&str) -> bool,
) -> Option<Vec<(&'s str, Node<'t>)>> {
    let callee = call
        .named_child(0)
        .filter(|_| call.kind() == "call_expression")?;
    let (_, kind) = source[callee.byte_range()].rsplit_once('.')?;
    is_kind(kind).then_some(())?;
    let list = call.named_child(1)?.named_child(0)?;
    let mut cursor = list.walk();
    let arguments = list.named_children(&mut cursor).filter_map(|argument| {
        let label = argument.child_by_field_name("name")?;
        let value = argument.child_by_field_name("value")?;
        Some((&source[label.byte_range()], value))
    });
    Some(arguments.collect())
}
