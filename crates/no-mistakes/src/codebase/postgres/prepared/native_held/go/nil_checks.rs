//! Go conditions that settle whether a connection was checked out.
use super::super::model::StmtIr;
use super::super::null_check::NullCheck;
use super::failed_checkouts::{checkout_failing_with, Failing};
use super::paths::{named_children, selector_path};
use super::GoCtx;
use tree_sitter::Node;

/// Recognizes `conn != nil` and `conn == nil`, and `err != nil` while `err` still comes from the
/// checkout, which leaves the connection nil.
pub(super) fn null_check(node: Node<'_>, ctx: &GoCtx<'_>) -> Option<NullCheck> {
    let (name, not_nil) = nil_comparison(node.child_by_field_name("condition")?, ctx)?;
    Some(match checkout_failing_with(&name, node, ctx) {
        Some(Failing {
            conn,
            certain: true,
        }) => NullCheck {
            name: conn,
            true_when_set: !not_nil,
        },
        _ => NullCheck {
            name,
            true_when_set: not_nil,
        },
    })
}

/// Reads `name != nil` or `name == nil`.
fn nil_comparison(condition: Node<'_>, ctx: &GoCtx<'_>) -> Option<(String, bool)> {
    let right = condition.child_by_field_name("right")?;
    let name = selector_path(condition.child_by_field_name("left")?, ctx)?;
    let not_nil = match ctx.text(condition.child_by_field_name("operator")?) {
        "!=" => true,
        "==" => false,
        _ => return None,
    };
    (right.kind() == "nil").then_some((name, not_nil))
}

/// Marks an arm that a failed checkout may reach, where `null_check` cannot tell: another test of
/// its error, such as `err != nil || conn == nil`, or an error that may come from elsewhere.
pub(super) fn mark_failed_checkout(
    condition: Option<Node<'_>>,
    node: Node<'_>,
    ctx: &GoCtx<'_>,
    arm: &mut Vec<StmtIr>,
) {
    let Some(condition) = condition else {
        return;
    };
    let is_if = node.kind() == "if_statement";
    let settles = is_if && nil_comparison(condition, ctx).is_some();
    let mut stack = vec![condition];
    while let Some(part) = stack.pop() {
        if part.kind() == "identifier" {
            let failing = checkout_failing_with(ctx.text(part), node, ctx);
            if let Some(failing) = failing.filter(|f| !(f.certain && settles)) {
                let handle = failing.conn;
                arm.insert(0, StmtIr::MaybeAbsent { handle });
                return;
            }
        }
        stack.extend(named_children(part));
    }
}
