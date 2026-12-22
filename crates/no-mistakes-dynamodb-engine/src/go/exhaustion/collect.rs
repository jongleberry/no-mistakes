use super::super::syntax::{arg, call, children, selector, text};
use super::helpers::{has_token, root_ident};
use crate::go::response::mentions;
use tree_sitter::Node;

pub(super) enum Store<'a> {
    No,
    // Appended, merged, keyed, or written to a field or pointer.
    Adds,
    // A plain assignment that the next failing chunk repeats.
    Over(Node<'a>, Node<'a>),
}

pub(super) fn collects<'a>(
    n: Node<'a>,
    s: &str,
    names: &[(&str, &str)],
    is_outer: &impl Fn(&str) -> bool,
) -> Store<'a> {
    let is_val = |id: &str| {
        names
            .iter()
            .any(|(name, field)| id == *name || id == *field)
    };
    if let Some(store) = overwrite(n, s, &is_val, is_outer) {
        return store;
    }
    if collects_with(n, s, &is_val, is_outer) {
        Store::Adds
    } else {
        Store::No
    }
}

fn overwrite<'a>(
    n: Node<'a>,
    s: &str,
    is_val: &dyn Fn(&str) -> bool,
    is_outer: &dyn Fn(&str) -> bool,
) -> Option<Store<'a>> {
    if n.kind() != "assignment_statement" || !has_token(n, "=") {
        return None;
    }
    let left: Vec<_> = children(n.child_by_field_name("left")?).collect();
    let right: Vec<_> = children(n.child_by_field_name("right")?).collect();
    let paired = left.len() == right.len();
    let mut slot = None;
    for (i, target) in left.iter().enumerate() {
        let value = *right.get(if paired { i } else { 0 })?;
        if !transfers(value, s, is_val) {
            continue;
        }
        if !root_ident(*target, s).is_some_and(is_outer) {
            // A pointer write is not tracked either.
            continue;
        }
        // An index keeps the earlier entries, as does a value that reads
        // its own target. Fields are not tracked.
        if target.kind() != "identifier" || mentions(value, s, text(*target, s)) {
            return Some(Store::Adds);
        }
        slot = Some(Store::Over(*target, value));
    }
    slot
}

fn collects_with(
    n: Node<'_>,
    s: &str,
    is_val: &dyn Fn(&str) -> bool,
    is_outer: &dyn Fn(&str) -> bool,
) -> bool {
    match n.kind() {
        "assignment_statement" if has_token(n, "=") => {
            n.child_by_field_name("right")
                .is_some_and(|r| children(r).any(|e| transfers(e, s, is_val)))
                && n.child_by_field_name("left")
                    .is_some_and(|l| children(l).any(|t| root_ident(t, s).is_some_and(is_outer)))
        }
        "expression_statement" => call(n).is_some_and(|c| {
            selector(c, s) == Some(("maps", "Copy"))
                && arg(c, 0)
                    .and_then(|a| root_ident(a, s))
                    .is_some_and(is_outer)
                && arg(c, 1).is_some_and(|a| transfers(a, s, is_val))
        }),
        "for_statement" => collects_range(n, s, is_val, is_outer),
        _ => false,
    }
}

fn collects_range(
    n: Node<'_>,
    s: &str,
    is_val: &dyn Fn(&str) -> bool,
    is_outer: &dyn Fn(&str) -> bool,
) -> bool {
    let Some(range) = children(n).find(|c| c.kind() == "range_clause") else {
        return false;
    };
    if !range
        .child_by_field_name("right")
        .is_some_and(|r| transfers(r, s, is_val))
    {
        return false;
    }
    let val_var = range.child_by_field_name("left").and_then(|l| {
        let mut ids = children(l).filter(|v| v.kind() == "identifier");
        let _key = ids.next()?;
        ids.next().map(|v| text(v, s)).filter(|v| *v != "_")
    });
    let in_loop = |id: &str| is_val(id) || val_var == Some(id);
    n.child_by_field_name("body")
        .is_some_and(|b| stores_in_body(b, s, &in_loop, is_outer))
}

fn stores_in_body(
    node: Node<'_>,
    s: &str,
    is_val: &dyn Fn(&str) -> bool,
    is_outer: &dyn Fn(&str) -> bool,
) -> bool {
    (collects_with(node, s, is_val, is_outer) && !replaces_outer(node, s, is_val, is_outer))
        || children(node).any(|c| stores_in_body(c, s, is_val, is_outer))
}

fn replaces_outer(
    node: Node<'_>,
    s: &str,
    is_val: &dyn Fn(&str) -> bool,
    is_outer: &dyn Fn(&str) -> bool,
) -> bool {
    let Some(Store::Over(target, value)) = overwrite(node, s, is_val, is_outer) else {
        return false;
    };
    !mentions(value, s, text(target, s))
}

pub(super) fn transfers(node: Node<'_>, s: &str, is_val: &dyn Fn(&str) -> bool) -> bool {
    match node.kind() {
        "identifier" => is_val(text(node, s)),
        "selector_expression" | "index_expression" => {
            is_val(text(node, s))
                || node
                    .child_by_field_name("operand")
                    .is_some_and(|o| transfers(o, s, is_val))
        }
        "parenthesized_expression" | "variadic_argument" | "unary_expression" => {
            node.named_child(0).is_some_and(|c| transfers(c, s, is_val))
        }
        "call_expression" => call_transfers(node, s, is_val),
        "composite_literal" | "literal_value" | "literal_element" | "keyed_element" => {
            children(node).any(|c| transfers(c, s, is_val))
        }
        _ => false,
    }
}

fn call_transfers(node: Node<'_>, s: &str, is_val: &dyn Fn(&str) -> bool) -> bool {
    let append_call = node
        .child_by_field_name("function")
        .is_some_and(|f| f.kind() == "identifier" && text(f, s) == "append")
        && node
            .child_by_field_name("arguments")
            .is_some_and(|a| children(a).any(|e| transfers(e, s, is_val)));
    let stdlib_call = match selector(node, s) {
        Some(("slices", "Concat")) => node
            .child_by_field_name("arguments")
            .is_some_and(|a| children(a).any(|e| transfers(e, s, is_val))),
        Some(("slices", "Collect" | "Clone") | ("maps", "Values" | "Clone")) => {
            arg(node, 0).is_some_and(|a| transfers(a, s, is_val))
        }
        _ => false,
    };
    append_call || stdlib_call
}
