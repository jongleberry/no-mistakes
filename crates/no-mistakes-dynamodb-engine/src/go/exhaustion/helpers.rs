use super::super::{
    response::mentions,
    retry::compact,
    syntax::{children, executable, text},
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
                && has_token(n, ":=")
        }
        _ => false,
    }
}

pub(super) fn has_token(n: Node<'_>, token: &str) -> bool {
    (0..n.child_count()).any(|i| n.child(i).is_some_and(|c| c.kind() == token))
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
        "range_clause" => {
            c.child_by_field_name("left")
                .is_some_and(|v| mentions(v, s, id))
                && c.child_by_field_name("right")
                    .is_none_or(|v| !mentions(v, s, id))
        }
        "for_clause" => c
            .child_by_field_name("initializer")
            .is_some_and(|v| replaces_stmt(v, s, id)),
        _ => false,
    });
    header
        || outer
            .child_by_field_name("body")
            .is_some_and(|body| replaces_in_block(body, retry, s, id))
}

fn replaces_in_block(block: Node<'_>, retry: Node<'_>, s: &str, id: &str) -> bool {
    let list = children(block)
        .find(|c| c.kind() == "statement_list")
        .unwrap_or(block);
    for stmt in children(list) {
        if stmt.start_byte() >= retry.start_byte() {
            break;
        }
        if stmt.end_byte() >= retry.end_byte() {
            return stmt.kind() == "block" && replaces_in_block(stmt, retry, s, id);
        }
        if replaces_stmt(stmt, s, id) {
            return true;
        }
    }
    false
}

fn replaces_stmt(stmt: Node<'_>, s: &str, id: &str) -> bool {
    let rhs_clean = |n: Node<'_>| {
        n.child_by_field_name("right")
            .is_none_or(|r| !mentions(r, s, id))
    };
    match stmt.kind() {
        "short_var_declaration" => {
            stmt.child_by_field_name("left")
                .is_some_and(|l| children(l).any(|v| v.kind() == "identifier" && text(v, s) == id))
                && rhs_clean(stmt)
        }
        "assignment_statement" if has_token(stmt, "=") => {
            stmt.child_by_field_name("left")
                .is_some_and(|l| children(l).any(|v| v.kind() == "identifier" && text(v, s) == id))
                && rhs_clean(stmt)
        }
        "var_declaration" => children(stmt).any(|spec| {
            spec.kind() == "var_spec"
                && children(spec).any(|v| v.kind() == "identifier" && text(v, s) == id)
                && spec
                    .child_by_field_name("value")
                    .is_none_or(|v| !mentions(v, s, id))
        }),
        _ => false,
    }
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
