//! Which of two places in a function body can run first.
use super::handoff_timing::runs;
use super::paths::named_children;
use std::iter::successors;
use tree_sitter::Node;

/// Whether `node` is under a `defer` whose enclosing function also contains `other` (or
/// `body` itself). A `defer` in an immediately called function literal runs when that literal
/// returns, so it delays `node` past code inside the literal, not after it.
pub(super) fn is_deferred_past(node: Node<'_>, other: Node<'_>, body: Node<'_>) -> bool {
    let mut cur = node;
    let mut deferred = false;
    while cur != body {
        let Some(parent) = cur.parent() else {
            break;
        };
        if parent.kind() == "defer_statement" {
            deferred = true;
        } else if parent.kind() == "func_literal" {
            if deferred && contains(parent, other) {
                return true;
            }
            deferred = false;
        }
        cur = parent;
    }
    deferred
}

fn contains(outer: Node<'_>, inner: Node<'_>) -> bool {
    outer.start_byte() <= inner.start_byte() && inner.end_byte() <= outer.end_byte()
}

/// Whether some path runs `first` and then `then`.
pub(super) fn can_precede(first: Node<'_>, then: Node<'_>, body: Node<'_>) -> bool {
    // An argument of `first` runs before it.
    if is_deferred_past(first, then, body)
        || successors(Some(then), Node::parent).any(|node| node == first)
    {
        return false;
    }
    let Some(shared) = shared_ancestor(first, then) else {
        return true;
    };
    let repeats = successors(Some(shared), Node::parent)
        .take_while(|node| *node != body)
        .any(|node| node.kind() == "for_statement" && !returns_after(first, node));
    repeats
        || (first.start_byte() < then.start_byte()
            && !returns_after(first, shared)
            && !in_other_arms(first, then, shared))
}

/// Whether every path that reaches `then` from the start of the shared part has run `first`.
pub(super) fn runs_before(first: Node<'_>, then: Node<'_>) -> bool {
    let Some(shared) = shared_ancestor(first, then) else {
        return false;
    };
    let mut child = first;
    let mut deferred = false;
    while let Some(parent) = child.parent().filter(|parent| *parent != shared) {
        match parent.kind() {
            "defer_statement" => deferred = true,
            "func_literal" => {
                if !runs(parent, child, first.start_byte()) {
                    return false;
                }
                deferred = false;
            }
            _ => {
                if !runs(parent, child, first.start_byte()) {
                    return false;
                }
            }
        }
        child = parent;
    }
    // In the shared part itself, an arm of an `if` is not certain to have run.
    !deferred
        && (shared.kind() != "if_statement" || runs(shared, child, first.start_byte()))
        && first.start_byte() < then.start_byte()
}

fn shared_ancestor<'a>(a: Node<'a>, b: Node<'a>) -> Option<Node<'a>> {
    successors(b.parent(), Node::parent)
        .find(|node| node.start_byte() <= a.start_byte() && a.end_byte() <= node.end_byte())
}

/// Whether the function returns after `node`, before it gets out to `top`. A `return` in a
/// function literal below `top` only leaves the literal.
fn returns_after(node: Node<'_>, top: Node<'_>) -> bool {
    let literals = successors(Some(node), Node::parent)
        .take_while(|parent| *parent != top)
        .filter(|parent| parent.kind() == "func_literal");
    let mut child = literals.last().unwrap_or(node);
    while child != top {
        if child.kind() == "return_statement" {
            return true;
        }
        let Some(parent) = child.parent().filter(|parent| *parent != top) else {
            return false;
        };
        if parent.kind() == "statement_list" {
            let mut later = successors(child.next_named_sibling(), Node::next_named_sibling);
            if later.any(|statement| statement.kind() == "return_statement") {
                return true;
            }
        }
        child = parent;
    }
    false
}

/// Whether `a` and `b` are in different arms of the `if`, `switch` or `select` at `shared`.
fn in_other_arms(a: Node<'_>, b: Node<'_>, shared: Node<'_>) -> bool {
    let arm = |node: Node<'_>| {
        named_children(shared).into_iter().find(|child| {
            child.start_byte() <= node.start_byte() && node.end_byte() <= child.end_byte()
        })
    };
    let (Some(first), Some(second)) = (arm(a), arm(b)) else {
        return false;
    };
    let is_arm = |child: Node<'_>| match shared.kind() {
        "if_statement" => ["consequence", "alternative"]
            .iter()
            .any(|field| shared.child_by_field_name(field) == Some(child)),
        "expression_switch_statement" | "type_switch_statement" | "select_statement" => {
            child.kind().ends_with("_case") && !falls_through(child)
        }
        _ => false,
    };
    first != second && is_arm(first) && is_arm(second)
}

fn falls_through(case: Node<'_>) -> bool {
    let mut stack = vec![case];
    while let Some(node) = stack.pop() {
        if node.kind() == "fallthrough_statement" {
            return true;
        }
        stack.extend(named_children(node));
    }
    false
}
