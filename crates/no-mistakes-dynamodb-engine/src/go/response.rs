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

// Empty pending items can end a retry loop. Nonempty leftovers instead
// require evidence that the caller sees the failure or gets the entries.
fn leftovers(stmt: Node<'_>, s: &str, out: &str, field: &str) -> Option<Path> {
    if stmt.kind() != "if_statement" || stmt.child_by_field_name("initializer").is_some() {
        return None;
    }
    let check = compact(stmt.child_by_field_name("condition")?, s);
    if check != format!("len({field})>0") && check != format!("len({field})!=0") {
        return None;
    }
    let block = stmt.child_by_field_name("consequence")?;
    let body = children(block).next()?;
    let last = children(body).last()?;
    let only = children(body).count() == 1;
    match last.kind() {
        "break_statement" | "continue_statement" if only => Some(Path::Discard),
        "return_statement" => {
            let values = children(last).flat_map(children);
            let mut empty = true;
            for v in values {
                if text(v, s) == out || compact(v, s) == field {
                    return Some(Path::Checked);
                }
                if v.kind() == "call_expression"
                    && matches!(
                        super::selector(v, s),
                        Some(("fmt", "Errorf") | ("errors", "New"))
                    )
                {
                    return Some(Path::Checked);
                }
                empty &= v.kind() == "nil";
            }
            Some(if only && empty {
                Path::Discard
            } else {
                Path::Uncertain
            })
        }
        "expression_statement"
            if call(last)
                .and_then(|c| c.child_by_field_name("function"))
                .is_some_and(|f| text(f, s) == "panic") =>
        {
            Some(Path::Checked)
        }
        _ => Some(Path::Uncertain),
    }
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
        if straight {
            if let Some(path) = leftovers(next, s, out, &field) {
                return Some(path);
            }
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

pub(super) fn exhaustion(mut node: Node<'_>, s: &str, pending: &str) -> Path {
    let root = node
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .is_some_and(|p| {
            matches!(
                p.kind(),
                "function_declaration" | "method_declaration" | "func_literal"
            )
        });
    while let Some(next) = node.next_named_sibling() {
        node = next;
        if let Some(path) = leftovers(next, s, pending, pending) {
            return path;
        }
        if next.kind() == "return_statement" {
            if children(next).flat_map(children).any(|v| {
                v.kind() == "call_expression"
                    && matches!(
                        super::selector(v, s),
                        Some(("fmt", "Errorf") | ("errors", "New"))
                    )
            }) {
                return Path::Checked;
            }
            if children(next)
                .flat_map(children)
                .any(|v| text(v, s) == pending)
            {
                return Path::Return;
            }
            if matches!(
                compact(next, s).as_str(),
                "returnnil" | "returnnil,nil" | "return"
            ) {
                return Path::Discard;
            }
        }
        if mentions(next, s, pending)
            || !matches!(
                next.kind(),
                "comment"
                    | "expression_statement"
                    | "short_var_declaration"
                    | "assignment_statement"
            )
        {
            return Path::Uncertain;
        }
    }
    if root {
        Path::Discard
    } else {
        Path::Uncertain
    }
}
