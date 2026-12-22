use super::retry::compact;
use super::syntax::{call, children, text};
use crate::native_retry::Path;
use tree_sitter::Node;

pub(super) fn exits(stmt: Node<'_>) -> bool {
    stmt.kind() == "if_statement"
        && stmt.child_by_field_name("alternative").is_none()
        && stmt.child_by_field_name("initializer").is_none()
        && stmt
            .child_by_field_name("consequence")
            .and_then(|block| children(block).next())
            .and_then(|body| children(body).last())
            .is_some_and(|last| matches!(last.kind(), "break_statement" | "return_statement"))
}

pub(super) fn guard(stmt: Node<'_>, s: &str, condition: &str) -> bool {
    exits(stmt)
        && stmt
            .child_by_field_name("condition")
            .is_some_and(|test| compact(test, s) == condition)
}

fn checked(stmt: Node<'_>, s: &str, field: &str) -> bool {
    if !exits(stmt) {
        return false;
    }
    let Some(test) = stmt.child_by_field_name("condition") else {
        return false;
    };
    let check = compact(test, s);
    check == format!("len({field})>0") || check == format!("len({field})!=0")
}

fn mentions(node: Node<'_>, s: &str, id: &str) -> bool {
    (node.kind() == "identifier" && text(node, s) == id)
        || children(node).any(|child| mentions(child, s, id))
}

fn assigned(c: Node<'_>, s: &str, key: &str) -> Option<Path> {
    let stmt = c.parent()?.parent()?;
    if stmt.kind() == "return_statement" {
        return Some(Path::Return);
    }
    if call(stmt) != Some(c) {
        return None;
    }
    let lhs = stmt.child_by_field_name("left")?;
    let id = lhs.named_child(0)?;
    if id.kind() != "identifier" {
        return None;
    }
    let out = text(id, s);
    if out == "_" {
        return Some(Path::Discard);
    }
    let err = text(lhs.named_child(1)?, s);
    let field = format!("{out}.{key}");
    let mut straight = true;
    for next in std::iter::successors(stmt.next_named_sibling(), |n| n.next_named_sibling()) {
        if next.is_extra() || guard(next, s, &format!("{err}!=nil")) {
            continue;
        }
        if straight && checked(next, s, &field) {
            return Some(Path::Checked);
        }
        if straight
            && next.kind() == "return_statement"
            && children(next.named_child(0)?).any(|v| text(v, s) == out || compact(v, s) == field)
        {
            return Some(Path::Return);
        }
        if mentions(next, s, out) {
            return None;
        }
        straight &= matches!(
            next.kind(),
            "expression_statement" | "short_var_declaration" | "assignment_statement"
        );
    }
    // An assignment can still be consumed outside this block.
    (stmt.kind() == "short_var_declaration" && stmt.parent()?.kind() == "statement_list")
        .then_some(Path::Discard)
}

pub(super) fn classify(c: Node<'_>, s: &str, key: &str) -> Path {
    if c.parent()
        .is_some_and(|p| p.kind() == "expression_statement")
    {
        return Path::Discard;
    }
    assigned(c, s, key).unwrap_or(Path::Uncertain)
}
