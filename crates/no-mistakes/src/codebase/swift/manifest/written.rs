use super::literal_helpers::LiteralHelpers;
use super::parser::TARGET_KINDS;
use crate::codebase::swift::source::parse_tree;
use tree_sitter::Node;

/// Reads one item of a list: what is called and the call, or the item twice.
type IsItem<'i, 't> = &'i mut dyn FnMut(Node<'t>, Node<'t>) -> bool;

/// Whether an expression is only a list of targets whose names, paths and
/// dependencies are literals. Any other form can add targets or dependencies.
pub(super) fn is_written_out(expression: &str, literal: &mut LiteralHelpers<'_, '_>) -> bool {
    let tree = parse_tree(expression);
    let root = tree.root_node();
    let list = root
        .named_child(0)
        .filter(|_| root.named_child_count() == 1);
    !root.has_error()
        && list.is_some_and(|list| {
            is_list(list, true, &mut |callee, call| match callee.kind() {
                "simple_identifier" if callee != call => {
                    literal.contains(&expression[callee.byte_range()])
                }
                _ => is_target(callee, call, expression),
            })
        })
}

/// `with_choice` allows `a ? b : c`: targets are found in both branches, but the
/// dependencies of a target are not.
pub(super) fn is_list<'t>(node: Node<'t>, with_choice: bool, is_item: IsItem<'_, 't>) -> bool {
    let mut part = |field| {
        node.child_by_field_name(field)
            .is_some_and(|part| is_list(part, with_choice, is_item))
    };
    match node.kind() {
        "array_literal" => {
            let mut cursor = node.walk();
            let mut items = node.named_children(&mut cursor);
            items.all(|item| item.is_extra() || is_list(item, with_choice, is_item))
        }
        "additive_expression" => part("lhs") && part("rhs"),
        "ternary_expression" => with_choice && part("if_true") && part("if_false"),
        "call_expression" => node
            .named_child(0)
            .is_some_and(|callee| is_called_list(callee, node, with_choice, is_item)),
        _ => is_item(node, node),
    }
}

/// `[...] + tests()` parses as a call of `[...] + tests`.
fn is_called_list<'t>(
    callee: Node<'t>,
    call: Node<'t>,
    with_choice: bool,
    is_item: IsItem<'_, 't>,
) -> bool {
    let (head, tail) = match callee.kind() {
        "additive_expression" => ("lhs", "rhs"),
        "ternary_expression" if with_choice => ("if_true", "if_false"),
        _ => return is_item(callee, call),
    };
    let part = |field| callee.child_by_field_name(field);
    part(head).is_some_and(|head| is_list(head, with_choice, is_item))
        && part(tail).is_some_and(|tail| is_called_list(tail, call, with_choice, is_item))
}

pub(super) fn is_target(callee: Node<'_>, call: Node<'_>, source: &str) -> bool {
    let Some(arguments) = call_arguments(callee, call, source, |name| {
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
            "dependencies" => is_list(value, false, &mut |callee, call| {
                is_dependency(callee, call, source)
            }),
            _ => true,
        };
        if !is_read {
            return false;
        }
    }
    is_named
}

fn is_dependency(callee: Node<'_>, call: Node<'_>, source: &str) -> bool {
    let is_kind = |name: &str| ["target", "product", "byName"].contains(&name);
    is_literal(call, source)
        || call_arguments(callee, call, source, is_kind).is_some_and(|arguments| {
            let mut arguments = arguments.into_iter();
            arguments.any(|(label, value)| label == "name" && is_literal(value, source))
        })
}

/// One string literal without escapes, as the manifest reader needs it.
fn is_literal(node: Node<'_>, source: &str) -> bool {
    node.kind() == "line_string_literal" && !source[node.byte_range()].contains('\\')
}

/// Labels and values of a call of `.kind(...)` or `Target.kind(...)`.
fn call_arguments<'t, 's>(
    callee: Node<'t>,
    call: Node<'t>,
    source: &'s str,
    is_kind: impl Fn(&str) -> bool,
) -> Option<Vec<(&'s str, Node<'t>)>> {
    let (owner, kind) = source[callee.byte_range()].rsplit_once('.')?;
    let is_name = |part: char| part.is_alphanumeric() || part.is_whitespace() || part == '.';
    (is_kind(kind) && owner.chars().all(is_name)).then_some(())?;
    let list = call.named_child(1)?.named_child(0)?;
    let mut cursor = list.walk();
    let arguments = list.named_children(&mut cursor).filter_map(|argument| {
        let label = argument.child_by_field_name("name")?;
        let value = argument.child_by_field_name("value")?;
        Some((&source[label.byte_range()], value))
    });
    Some(arguments.collect())
}
