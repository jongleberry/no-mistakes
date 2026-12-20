use super::go::GoCtx;
use super::go_eval::eval_expr;
use super::PathKind;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

pub(super) fn bind_assign(
    node: Node<'_>,
    ctx: &GoCtx<'_>,
    t_names: &HashSet<String>,
    locals: &mut HashMap<String, PathKind>,
) {
    let (Some(l), Some(r)) = (
        node.child_by_field_name("left"),
        node.child_by_field_name("right"),
    ) else {
        return;
    };
    // Go evaluates all right-hand expressions before updating any target.
    let values: Vec<_> = r
        .named_children(&mut r.walk())
        .filter(|expr| !expr.is_extra())
        .map(|expr| eval_expr(expr, ctx, t_names, locals))
        .collect();
    let targets: Vec<_> = l
        .named_children(&mut l.walk())
        .filter(|expr| !expr.is_extra())
        .collect();
    let pair = targets.len() == 2
        && matches!(
            values.as_slice(),
            [PathKind::Root("os.Getwd", 0) | PathKind::OwnedTemp(0)]
        );
    let mut values = (targets.len() == values.len() || pair)
        .then_some(values)
        .into_iter()
        .flatten();
    let cond = is_conditional_write(node);
    let assign = node.kind() == "assignment_statement";
    for lhs in targets {
        let value = values.next().unwrap_or(PathKind::Unresolved);
        if lhs.kind() != "identifier" {
            continue;
        }
        let name = &ctx.source[lhs.byte_range()];
        let next = if cond && (assign || locals.contains_key(name)) {
            PathKind::Unresolved
        } else {
            value
        };
        locals.insert(name.to_owned(), next);
    }
}

fn is_conditional_write(node: Node<'_>) -> bool {
    std::iter::successors(node.parent(), |n| n.parent())
        .take_while(|n| !matches!(n.kind(), "function_declaration" | "func_literal"))
        .any(|n| {
            matches!(
                n.kind(),
                "if_statement"
                    | "expression_switch_statement"
                    | "type_switch_statement"
                    | "select_statement"
                    | "for_statement"
            )
        })
}
