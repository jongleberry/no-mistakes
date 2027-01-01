//! Which C# code can fail without a call.
use super::super::effect::Effect;
use super::helpers::unwrap_await_status;
use super::CsCtx;
use tree_sitter::Node;

pub(super) fn expr_effect(expr: Node<'_>, ctx: &CsCtx<'_>) -> Effect {
    let (inner, awaited) = unwrap_await_status(expr, ctx);
    if (awaited && inner.kind() != "invocation_expression")
        || inner.kind() == "element_access_expression"
    {
        return Effect::Throws;
    }
    if cannot_fail(inner, ctx) {
        Effect::None
    } else {
        Effect::Undecided
    }
}

fn cannot_fail(expr: Node<'_>, ctx: &CsCtx<'_>) -> bool {
    let mut cursor = expr.walk();
    let mut parts = expr.named_children(&mut cursor);
    match expr.kind() {
        "identifier" | "this" | "this_expression" | "lambda_expression" => true,
        "anonymous_method_expression" => true,
        // The operands are checked, and an operator on names or literals does not fail.
        "binary_expression" => {
            let operator = expr.child_by_field_name("operator").map(|op| ctx.text(op));
            matches!(
                operator,
                Some("==" | "!=" | "<" | ">" | "<=" | ">=" | "&&" | "||")
            ) && parts.all(|part| cannot_fail(part, ctx))
        }
        "is_pattern_expression"
        | "negated_pattern"
        | "constant_pattern"
        | "parenthesized_expression" => parts.all(|part| cannot_fail(part, ctx)),
        "prefix_unary_expression" => {
            ctx.text(expr).starts_with('!') && parts.all(|part| cannot_fail(part, ctx))
        }
        "assignment_expression" => {
            let operator = expr.child_by_field_name("operator").map(|op| ctx.text(op));
            operator == Some("=") && parts.all(|part| cannot_fail(part, ctx))
        }
        kind => kind.ends_with("_literal"),
    }
}

/// The effect of a statement next to its expressions and body.
pub(super) fn stmt_effect(node: Node<'_>) -> Effect {
    let mut cursor = node.walk();
    match node.kind() {
        // Each step of `await foreach` awaits the source.
        "foreach_statement"
            if node
                .children(&mut cursor)
                .any(|part| part.kind() == "await") =>
        {
            Effect::Throws
        }
        "foreach_statement" | "yield_statement" => Effect::Undecided,
        _ => Effect::None,
    }
}
