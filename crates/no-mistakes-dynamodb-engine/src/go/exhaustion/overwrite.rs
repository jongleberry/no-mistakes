//! A plain `=` that leaves only the latest chunk's leftovers in a variable.
//! Anything that might keep or surface the earlier ones counts as saving them.
use super::super::{
    response::mentions,
    syntax::{arg, children, selector, text},
};
use super::helpers::has_token;
use tree_sitter::Node;

pub(super) fn overwrites(
    f: Node<'_>,
    n: Node<'_>,
    s: &str,
    names: &[(&str, &str)],
    is_outer: &impl Fn(&str) -> bool,
) -> bool {
    if n.kind() != "assignment_statement" || !has_token(n, "=") {
        return false;
    }
    let outermost = std::iter::successors(Some(n), Node::parent)
        .take_while(|v| *v != f)
        .filter(|v| v.kind() == "for_statement")
        .last();
    let sides = ["left", "right"].map(|k| n.child_by_field_name(k));
    let (Some(outermost), [Some(left), Some(right)]) = (outermost, sides) else {
        return false;
    };
    let (mut targets, mut values) = (children(left), children(right));
    let (Some(target), Some(value), None) = (targets.next(), values.next(), targets.next()) else {
        return false;
    };
    let name = text(target, s);
    target.kind() == "identifier"
        && leftovers(value, s, names)
        && is_outer(name)
        && mentioned(outermost, s, name) == 1
        && !tested(f, s, name)
        && !leaves(outermost, n.end_byte(), s)
}

fn mentioned(n: Node<'_>, s: &str, name: &str) -> usize {
    let here = usize::from(n.kind() == "identifier" && text(n, s) == name);
    here + children(n).map(|c| mentioned(c, s, name)).sum::<usize>()
}

// `pending`, a field of it, or a copy.
fn leftovers(value: Node<'_>, s: &str, names: &[(&str, &str)]) -> bool {
    if names.iter().any(|(_, field)| text(value, s) == *field) {
        return true;
    }
    let inner = match value.kind() {
        "selector_expression" | "index_expression" | "slice_expression" => {
            value.child_by_field_name("operand")
        }
        "parenthesized_expression" => value.named_child(0),
        "call_expression" if matches!(selector(value, s), Some(("maps" | "slices", "Clone"))) => {
            arg(value, 0)
        }
        _ => None,
    };
    inner.is_some_and(|v| leftovers(v, s, names))
}

// Whether a condition anywhere in the function reads `name`.
fn tested(n: Node<'_>, s: &str, name: &str) -> bool {
    let read = |v: Option<Node<'_>>| v.is_some_and(|v| mentions(v, s, name));
    let here = match n.kind() {
        "if_statement" => {
            read(n.child_by_field_name("condition")) || read(n.child_by_field_name("initializer"))
        }
        "for_statement" => children(n)
            .filter(|c| c.kind() != "block")
            .any(|c| mentions(c, s, name)),
        "expression_switch_statement" | "type_switch_statement" | "expression_case" => {
            read(n.child_by_field_name("value"))
        }
        "binary_expression" => read(Some(n)),
        _ => false,
    };
    here || children(n).any(|c| tested(c, s, name))
}

// Whether the loop can end after byte `from`, so the next chunk never overwrites.
fn leaves(n: Node<'_>, from: usize, s: &str) -> bool {
    let fails = || {
        n.kind() == "expression_statement"
            && matches!(
                super::exit(n, s, crate::native_retry::Path::Preserve),
                crate::native_retry::Exit::Failure
            )
    };
    let ends = matches!(
        n.kind(),
        "break_statement" | "return_statement" | "goto_statement"
    );
    n.start_byte() >= from && (ends || fails())
        || n.kind() != "func_literal" && children(n).any(|c| leaves(c, from, s))
}
