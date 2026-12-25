use super::dependencies::dependency_arguments;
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
    !no_mistakes_rule_kernel::syntax::has_syntax_error(root)
        && list.is_some_and(|list| {
            is_list(list, &mut |callee, call| match callee.kind() {
                "simple_identifier" if callee != call => {
                    literal.contains(&expression[callee.byte_range()])
                }
                _ => is_target(callee, call, expression),
            })
        })
}

/// Both branches of `a ? b : c` count.
pub(super) fn is_list<'t>(node: Node<'t>, is_item: IsItem<'_, 't>) -> bool {
    let mut part = |field| {
        node.child_by_field_name(field)
            .is_some_and(|part| is_list(part, is_item))
    };
    match node.kind() {
        "array_literal" => {
            let mut cursor = node.walk();
            let mut items = node.named_children(&mut cursor);
            items.all(|item| item.is_extra() || is_element(item, is_item))
        }
        "additive_expression" => part("lhs") && part("rhs"),
        "ternary_expression" => part("if_true") && part("if_false"),
        "tuple_expression" if node.named_child_count() == 1 => node
            .named_child(0)
            .is_some_and(|inner| is_list(inner, is_item)),
        "call_expression" => node
            .named_child(0)
            .is_some_and(|callee| is_called_list(callee, node, is_item)),
        _ => is_item(node, node),
    }
}

fn is_element<'t>(item: Node<'t>, is_item: IsItem<'_, 't>) -> bool {
    let mut part = |part: Option<Node<'t>>| part.is_some_and(|part| is_element(part, is_item));
    match item.kind() {
        // Two parts of one name, not two lists.
        "additive_expression" => is_item(item, item),
        "ternary_expression" => {
            part(item.child_by_field_name("if_true")) && part(item.child_by_field_name("if_false"))
        }
        "tuple_expression" if item.named_child_count() == 1 => part(item.named_child(0)),
        _ => is_list(item, is_item),
    }
}

/// Passes each item written in a list, or in lists joined by `+`, to `read`.
/// Returns whether that is the whole list and `read` took every item.
pub(super) fn read_items<'t>(list: Node<'t>, read: &mut dyn FnMut(Node<'t>) -> bool) -> bool {
    let mut is_whole = true;
    is_list(list, &mut |_, item| {
        let is_written = std::iter::successors(item.parent(), |node| node.parent())
            .find(|node| !["ternary_expression", "tuple_expression"].contains(&node.kind()))
            .is_some_and(|around| around.kind() == "array_literal");
        if is_written {
            is_whole &= read(item);
            return true;
        }
        is_whole = false;
        // `["Core"].filter { ... }` starts with a list that can be read, and so
        // does `(["Core"] + extra).filter { ... }`.
        let start = std::iter::successors(Some(item), |node| {
            let first = node.named_child(0)?;
            (first.start_byte() == item.start_byte()).then_some(first)
        })
        .find(|node| match node.kind() {
            "tuple_expression" => node.named_child_count() == 1,
            kind => kind == "array_literal",
        });
        if let Some(start) = start {
            read_items(start, read);
        }
        true
    });
    is_whole
}

/// `[...] + tests()` parses as a call of `[...] + tests`.
fn is_called_list<'t>(callee: Node<'t>, call: Node<'t>, is_item: IsItem<'_, 't>) -> bool {
    let (head, tail) = match callee.kind() {
        "additive_expression" => ("lhs", "rhs"),
        "ternary_expression" => ("if_true", "if_false"),
        _ => return is_item(callee, call),
    };
    let part = |field| callee.child_by_field_name(field);
    part(head).is_some_and(|head| is_list(head, is_item))
        && part(tail).is_some_and(|tail| is_called_list(tail, call, is_item))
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
            "dependencies" => reads_dependencies(value, source),
            _ => true,
        };
        if !is_read {
            return false;
        }
    }
    is_named
}

/// Whether every item is a literal, or a dependency with a literal name and package.
pub(super) fn reads_dependencies(list: Node<'_>, source: &str) -> bool {
    is_list(list, &mut |callee, call| {
        is_dependency(callee, call, source)
    })
}

fn is_dependency(callee: Node<'_>, call: Node<'_>, source: &str) -> bool {
    is_literal(call, source)
        || dependency_arguments(callee, call, source).is_some_and(|arguments| {
            arguments.iter().any(|(label, _)| *label == "name")
                && arguments.iter().all(|(label, value)| match *label {
                    "name" => is_literal(*value, source),
                    "package" => value.kind() == "nil_literal" || is_literal(*value, source),
                    _ => true,
                })
        })
}

/// One string literal without escapes, as the manifest reader needs it.
pub(super) fn is_literal(node: Node<'_>, source: &str) -> bool {
    node.kind() == "line_string_literal" && !source[node.byte_range()].contains('\\')
}

/// Labels and values of a call of `.kind(...)` or `Target.kind(...)`.
pub(super) fn call_arguments<'t, 's>(
    callee: Node<'t>,
    call: Node<'t>,
    source: &'s str,
    is_kind: impl Fn(&str) -> bool,
) -> Option<Vec<(&'s str, Node<'t>)>> {
    let (owner, kind) = source[callee.byte_range()].rsplit_once('.')?;
    let is_name = |part: char| part.is_alphanumeric() || part.is_whitespace() || part == '.';
    (is_kind(kind) && owner.chars().all(is_name)).then_some(())?;
    Some(labeled_values(call.named_child(1)?.named_child(0)?, source))
}

pub(super) fn labeled_values<'t, 's>(list: Node<'t>, source: &'s str) -> Vec<(&'s str, Node<'t>)> {
    let arguments = argument_values(list, source).into_iter();
    arguments
        .filter_map(|(label, value)| Some((label?, value)))
        .collect()
}

/// Every argument, also one without a label.
pub(super) fn argument_values<'t, 's>(
    list: Node<'t>,
    source: &'s str,
) -> Vec<(Option<&'s str>, Node<'t>)> {
    let mut cursor = list.walk();
    let arguments = list.named_children(&mut cursor).filter_map(|argument| {
        let label = argument.child_by_field_name("name");
        let value = argument.child_by_field_name("value")?;
        Some((label.map(|label| &source[label.byte_range()]), value))
    });
    arguments.collect()
}
