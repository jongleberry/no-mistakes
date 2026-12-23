//! Go conditions that settle whether a connection was checked out.
use super::super::null_check::NullCheck;
use super::paths::{ident_target, named_children, selector_call, selector_path};
use super::types::is_acquire_method;
use super::GoCtx;
use tree_sitter::Node;

/// Recognizes `conn != nil` and `conn == nil`, and `err != nil` right after the checkout that
/// sets `err`, which leaves the connection nil.
pub(super) fn null_check(node: Node<'_>, ctx: &GoCtx<'_>) -> Option<NullCheck> {
    let condition = node.child_by_field_name("condition")?;
    let right = condition.child_by_field_name("right")?;
    let name = selector_path(condition.child_by_field_name("left")?, ctx)?;
    let not_nil = match ctx.text(condition.child_by_field_name("operator")?) {
        "!=" => true,
        "==" => false,
        _ => return None,
    };
    if right.kind() != "nil" {
        return None;
    }
    Some(match checkout_failing_with(&name, node, ctx) {
        Some(conn) => NullCheck {
            name: conn,
            true_when_set: !not_nil,
        },
        None => NullCheck {
            name,
            true_when_set: not_nil,
        },
    })
}

/// The connection of the checkout just before `node`, or in its initializer, that sets `err`.
fn checkout_failing_with(err: &str, node: Node<'_>, ctx: &GoCtx<'_>) -> Option<String> {
    let assign = node.child_by_field_name("initializer").or_else(|| {
        std::iter::successors(node.prev_named_sibling(), Node::prev_named_sibling)
            .find(|sibling| sibling.kind() != "comment")
    })?;
    let [conn, error] = named_children(assign.child_by_field_name("left")?)[..] else {
        return None;
    };
    let [call] = named_children(assign.child_by_field_name("right")?)[..] else {
        return None;
    };
    let (_, method) = selector_call(call, ctx)?;
    (is_acquire_method(&method) && ctx.text(error) == err)
        .then(|| ident_target(conn, ctx))
        .flatten()
}
