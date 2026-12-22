use super::super::{
    response::mentions,
    retry::compact,
    syntax::{call, children, executable, text},
};
use tree_sitter::Node;

pub(super) fn function(node: Node<'_>) -> Option<Node<'_>> {
    std::iter::successors(node.parent(), Node::parent).find(|n| {
        matches!(
            n.kind(),
            "function_declaration" | "method_declaration" | "func_literal"
        )
    })
}

pub(super) fn declares(n: Node<'_>, s: &str, id: &str) -> bool {
    children(n).any(|p| children(p).any(|v| v.kind() == "identifier" && text(v, s) == id))
}

fn declares_node(n: Node<'_>, s: &str, id: &str) -> bool {
    match n.kind() {
        "short_var_declaration" => n
            .child_by_field_name("left")
            .is_some_and(|v| mentions(v, s, id)),
        "var_spec" => children(n).any(|v| v.kind() == "identifier" && text(v, s) == id),
        "range_clause" => {
            n.child_by_field_name("left")
                .is_some_and(|v| mentions(v, s, id))
                && (0..n.child_count()).any(|i| n.child(i).is_some_and(|c| c.kind() == ":="))
        }
        _ => false,
    }
}

pub(super) fn local(f: Node<'_>, node: Node<'_>, s: &str, id: &str, named: bool) -> bool {
    executable(f, true)
        .take_while(|v| v.start_byte() < node.start_byte())
        .filter(|v| super::super::scope_end(*v) >= node.end_byte())
        // In the function block, a short declaration reuses the result.
        .filter(|n| !named || n.parent().and_then(|p| p.parent()) != f.child_by_field_name("body"))
        .any(|n| declares_node(n, s, id))
}

pub(super) fn is_outer_binding(
    f: Node<'_>,
    outer: Node<'_>,
    stmt: Node<'_>,
    s: &str,
    id: &str,
) -> bool {
    let param = ["receiver", "parameters", "result"]
        .iter()
        .filter_map(|k| f.child_by_field_name(k))
        .any(|v| declares(v, s, id));
    if !param && !local(f, outer, s, id, false) {
        return false;
    }
    !executable(outer, true)
        .take_while(|v| v.start_byte() < stmt.start_byte())
        .filter(|v| super::super::scope_end(*v) >= stmt.end_byte())
        .any(|n| declares_node(n, s, id))
}

pub(super) fn replaces_pending(outer: Node<'_>, retry: Node<'_>, s: &str, id: &str) -> bool {
    let header = children(outer).any(|c| match c.kind() {
        "range_clause" => c
            .child_by_field_name("left")
            .is_some_and(|v| mentions(v, s, id)),
        "for_clause" => ["initializer", "update"]
            .iter()
            .filter_map(|k| c.child_by_field_name(k))
            .any(|v| mentions(v, s, id)),
        _ => false,
    });
    header
        || executable(outer, true)
            .take_while(|v| v.start_byte() < retry.start_byte())
            .any(|n| match n.kind() {
                "assignment_statement" => n
                    .child_by_field_name("left")
                    .is_some_and(|v| mentions(v, s, id)),
                _ => declares_node(n, s, id),
            })
}

pub(super) fn declared_in(outer: Node<'_>, retry: Node<'_>, s: &str, id: &str) -> bool {
    children(outer).any(|c| c.kind() == "range_clause" && declares_node(c, s, id))
        || executable(outer, true)
            .take_while(|v| v.start_byte() < retry.start_byte())
            .filter(|v| super::super::scope_end(*v) >= retry.end_byte())
            .any(|n| declares_node(n, s, id))
}

pub(super) fn empty(stmt: Node<'_>, s: &str, field: &str) -> bool {
    stmt.kind() == "if_statement"
        && stmt.child_by_field_name("initializer").is_none()
        && stmt
            .child_by_field_name("condition")
            .is_some_and(|c| compact(c, s) == format!("len({field})==0"))
}

pub(super) fn method_root<'a>(c: Node<'a>, s: &'a str) -> Option<&'a str> {
    let func = c.child_by_field_name("function")?;
    (func.kind() == "selector_expression")
        .then(|| root_ident(func.child_by_field_name("operand")?, s))
        .flatten()
}

pub(super) fn root_ident<'a>(mut node: Node<'a>, s: &'a str) -> Option<&'a str> {
    loop {
        match node.kind() {
            "identifier" => return Some(text(node, s)),
            "index_expression" | "selector_expression" => {
                node = node.child_by_field_name("operand")?;
            }
            "parenthesized_expression" => node = node.named_child(0)?,
            _ => return None,
        }
    }
}

pub(super) fn collects(
    n: Node<'_>,
    s: &str,
    reads: &impl Fn(Node<'_>) -> bool,
    is_outer: &impl Fn(&str) -> bool,
) -> bool {
    match n.kind() {
        "assignment_statement" => {
            n.child_by_field_name("right").is_some_and(reads)
                && n.child_by_field_name("left")
                    .is_some_and(|l| children(l).any(|t| root_ident(t, s).is_some_and(is_outer)))
        }
        "expression_statement" => call(n).is_some_and(|c| {
            c.child_by_field_name("arguments").is_some_and(reads)
                && method_root(c, s).is_some_and(is_outer)
        }),
        "for_statement" => {
            children(n)
                .find(|c| c.kind() == "range_clause")
                .and_then(|r| r.child_by_field_name("right"))
                .is_some_and(reads)
                && n.child_by_field_name("body")
                    .is_some_and(|b| writes_outer(b, s, is_outer))
        }
        _ => false,
    }
}

fn writes_outer(node: Node<'_>, s: &str, is_outer: &impl Fn(&str) -> bool) -> bool {
    match node.kind() {
        "assignment_statement" => node
            .child_by_field_name("left")
            .is_some_and(|l| children(l).any(|t| root_ident(t, s).is_some_and(is_outer))),
        "expression_statement" => {
            call(node).is_some_and(|c| method_root(c, s).is_some_and(is_outer))
        }
        _ => children(node).any(|c| writes_outer(c, s, is_outer)),
    }
}
