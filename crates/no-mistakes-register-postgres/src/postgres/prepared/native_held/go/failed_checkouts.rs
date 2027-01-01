//! Finds the Go checkout whose failure an error variable holds.
use super::paths::{ident_target, named_children, selector_call};
use super::returns::is_func;
use super::types::is_acquire_method;
use super::GoCtx;
use std::collections::BTreeSet;
use std::iter::successors;
use tree_sitter::Node;

/// The connection that is nil when the error is set.
pub(super) struct Failing {
    pub(super) conn: String,
    /// Whether the test comes right after the checkout, so that nothing else can set the error.
    pub(super) certain: bool,
}

/// Searches back from `node` for the statement that last set `err`, and returns its checkout.
pub(super) fn checkout_failing_with(err: &str, node: Node<'_>, ctx: &GoCtx<'_>) -> Option<Failing> {
    if !ctx.checkout_errors.contains(err) {
        return None;
    }
    let initializer = node.child_by_field_name("initializer");
    let adjacent = initializer.or_else(|| {
        successors(node.prev_named_sibling(), Node::prev_named_sibling)
            .find(|stmt| stmt.kind() != "comment")
    });
    let before = successors(Some(node), |node| {
        let outside = || node.parent().filter(|parent| !is_func(*parent));
        node.prev_named_sibling().or_else(outside)
    });
    // The statement that a step out of a block reaches contains `node`, so it did not run before.
    let ran = before
        .skip(1)
        .filter(|stmt| stmt.end_byte() <= node.start_byte());
    for stmt in initializer.into_iter().chain(ran) {
        // A deferred function sets the error only when the function returns.
        if stmt.kind() == "defer_statement" {
            continue;
        }
        let own = is_assignment(stmt) || stmt.kind() == "var_declaration";
        for (left, right) in assignments(stmt, own) {
            if !left.iter().any(|name| ctx.text(*name) == err) {
                continue;
            }
            if let Some(conn) = checkout_target(&left, &right, err, ctx) {
                return Some(Failing {
                    conn,
                    certain: own && adjacent == Some(stmt),
                });
            }
            // `err = wrap(err)` keeps the failure. Another value replaces it.
            if own && !right.iter().any(|value| mentions(*value, err, ctx)) {
                return None;
            }
        }
    }
    None
}

fn is_assignment(node: Node<'_>) -> bool {
    matches!(
        node.kind(),
        "short_var_declaration" | "assignment_statement" | "range_clause"
    )
}

type Sides<'a> = (Vec<Node<'a>>, Vec<Node<'a>>);

fn sides(node: Node<'_>) -> Option<Sides<'_>> {
    if node.kind() == "var_spec" {
        let mut cursor = node.walk();
        let names = node.children_by_field_name("name", &mut cursor).collect();
        return Some((names, named_children(node.child_by_field_name("value")?)));
    }
    let side = |name| node.child_by_field_name(name).map(named_children);
    is_assignment(node).then(|| side("left").zip(side("right")))?
}

/// The assignments in `stmt`. In a nested block, `:=` and `var` declare another variable.
fn assignments(stmt: Node<'_>, own: bool) -> Vec<Sides<'_>> {
    let mut found = Vec::new();
    let mut stack = vec![stmt];
    while let Some(node) = stack.pop() {
        let sets = own || node.kind() == "assignment_statement";
        match sides(node).filter(|_| sets) {
            Some(sides) => found.push(sides),
            None => stack.extend(named_children(node)),
        }
    }
    found
}

/// Every name that a checkout in the file sets to its error.
pub(super) fn collect_errors(root: Node<'_>, ctx: &GoCtx<'_>) -> BTreeSet<String> {
    let mut errors = BTreeSet::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if let Some((left, right)) = sides(node) {
            if let Some(error) = left.last().map(|name| ctx.text(*name)) {
                let is_checkout = checkout_target(&left, &right, error, ctx).is_some();
                errors.extend(is_checkout.then(|| error.to_owned()));
            }
        }
        stack.extend(named_children(node));
    }
    errors
}

fn checkout_target(
    left: &[Node<'_>],
    right: &[Node<'_>],
    err: &str,
    ctx: &GoCtx<'_>,
) -> Option<String> {
    let ([conn, error], [call]) = (left, right) else {
        return None;
    };
    let (_, method) = selector_call(*call, ctx)?;
    (is_acquire_method(&method) && ctx.text(*error) == err)
        .then(|| ident_target(*conn, ctx))
        .flatten()
}

fn mentions(node: Node<'_>, name: &str, ctx: &GoCtx<'_>) -> bool {
    (node.kind() == "identifier" && ctx.text(node) == name)
        || named_children(node)
            .into_iter()
            .any(|child| mentions(child, name, ctx))
}
