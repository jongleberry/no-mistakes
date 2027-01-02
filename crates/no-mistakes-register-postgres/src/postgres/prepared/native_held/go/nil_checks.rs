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
    if let Some(guard) = failed_checkout_guard(condition, node, ctx) {
        arm.insert(0, guard);
    }
}

fn failed_checkout_guard(
    condition: Option<Node<'_>>,
    node: Node<'_>,
    ctx: &GoCtx<'_>,
) -> Option<StmtIr> {
    let condition = condition?;
    let is_if = node.kind() == "if_statement";
    let settles = is_if && nil_comparison(condition, ctx).is_some();
    let mut stack = vec![condition];
    while let Some(part) = stack.pop() {
        if part.kind() == "identifier" {
            let failing = checkout_failing_with(ctx.text(part), node, ctx);
            if let Some(failing) = failing.filter(|f| !(f.certain && settles)) {
                return Some(StmtIr::MaybeAbsent {
                    handle: failing.conn,
                });
            }
        }
        stack.extend(named_children(part));
    }
    None
}

/// Computes the checkout guard for each case of a Go `switch` statement.
pub(super) fn switch_case_guards(
    node: Node<'_>,
    switched: Option<Node<'_>>,
    cases: &[Node<'_>],
    ctx: &GoCtx<'_>,
) -> Vec<Option<StmtIr>> {
    match switched {
        Some(val) if val.kind() == "identifier" => {
            let Some(failing) = checkout_failing_with(ctx.text(val), node, ctx) else {
                return vec![None; cases.len()];
            };
            switched_error_guards(failing, cases, ctx)
        }
        Some(_) => cases
            .iter()
            .map(|case| {
                failed_checkout_guard(case.child_by_field_name("value").or(switched), node, ctx)
            })
            .collect(),
        None => tagless_error_guards(node, cases, ctx),
    }
}

fn switched_error_guards(
    failing: Failing,
    cases: &[Node<'_>],
    ctx: &GoCtx<'_>,
) -> Vec<Option<StmtIr>> {
    let mut nil_seen = false;
    let absent = || StmtIr::Absent {
        handle: failing.conn.clone(),
    };
    let maybe = || StmtIr::MaybeAbsent {
        handle: failing.conn.clone(),
    };
    cases
        .iter()
        .map(|case| {
            let is_type = case.kind() == "type_case";
            if !is_type && case.kind() != "expression_case" {
                return (case.kind() == "default_case").then(|| {
                    if failing.certain && nil_seen {
                        absent()
                    } else {
                        maybe()
                    }
                });
            }
            let items: Vec<_> = if is_type {
                named_children(*case)
                    .into_iter()
                    .filter(|n| !matches!(n.kind(), "statement_list" | "comment"))
                    .collect()
            } else {
                case.child_by_field_name("value")
                    .map(named_children)
                    .unwrap_or_default()
            };
            let is_nil =
                |n: &Node<'_>| n.kind() == "nil" || (is_type && ctx.text(*n).trim() == "nil");
            let all_nil = !items.is_empty() && items.iter().all(is_nil);
            let any_nil = items.iter().any(is_nil);
            nil_seen |= any_nil;
            if all_nil {
                None
            } else if !any_nil && failing.certain && (is_type || nil_seen) {
                Some(absent())
            } else {
                Some(maybe())
            }
        })
        .collect()
}

fn tagless_error_guards(
    node: Node<'_>,
    cases: &[Node<'_>],
    ctx: &GoCtx<'_>,
) -> Vec<Option<StmtIr>> {
    let mut nil_handled: Option<String> = None;
    cases
        .iter()
        .map(|case| match case.kind() {
            "expression_case" => {
                let value = case.child_by_field_name("value");
                let items = value.map(named_children).unwrap_or_default();
                let cmp = match items[..] {
                    [expr] => nil_comparison(expr, ctx),
                    _ => None,
                };
                if let Some((name, not_nil)) = cmp {
                    return match checkout_failing_with(&name, node, ctx) {
                        Some(Failing {
                            conn,
                            certain: true,
                        }) if not_nil => Some(StmtIr::Absent { handle: conn }),
                        Some(Failing {
                            conn,
                            certain: true,
                        }) => {
                            nil_handled = Some(conn);
                            None
                        }
                        Some(Failing { conn, .. }) => {
                            not_nil.then_some(StmtIr::MaybeAbsent { handle: conn })
                        }
                        None => (!not_nil).then_some(StmtIr::Absent { handle: name }),
                    };
                }
                nil_handled
                    .as_ref()
                    .map(|conn| StmtIr::Absent {
                        handle: conn.clone(),
                    })
                    .or_else(|| failed_checkout_guard(value, node, ctx))
            }
            "default_case" => nil_handled.as_ref().map(|conn| StmtIr::Absent {
                handle: conn.clone(),
            }),
            _ => None,
        })
        .collect()
}
