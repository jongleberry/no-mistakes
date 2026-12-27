//! Root names: the bare identifiers an expression's object or a target's
//! current value belongs to, through member chains and selections.

use super::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

/// The root identifier a write through `expression` reaches, behind any
/// member chain and TS wrapping.
pub(in crate::embedded::walk) fn write_root_names(
    expression: &Expression<'_>,
    out: &mut Vec<String>,
) {
    match unwrap_ts_wrappers(expression) {
        Expression::Identifier(id) => out.push(id.name.to_string()),
        Expression::StaticMemberExpression(member) => write_root_names(&member.object, out),
        Expression::ComputedMemberExpression(member) => write_root_names(&member.object, out),
        // A sequence evaluates to its final operand, so that operand alone
        // is what the expression passes. A conditional or logical selection
        // evaluates to either arm, so a write through it may target what
        // either one holds.
        Expression::SequenceExpression(sequence) => {
            if let Some(last) = sequence.expressions.last() {
                write_root_names(last, out);
            }
        }
        // Awaiting a non-thenable returns the object itself, so the awaited
        // operand's roots are the expression's own. An optional chain over a
        // present receiver evaluates to the member exactly as the plain
        // member does.
        Expression::AwaitExpression(awaited) => write_root_names(&awaited.argument, out),
        Expression::ChainExpression(chain) => {
            if let oxc_ast::ast::ChainElement::StaticMemberExpression(member) = &chain.expression {
                write_root_names(&member.object, out);
            }
            if let oxc_ast::ast::ChainElement::ComputedMemberExpression(member) = &chain.expression
            {
                write_root_names(&member.object, out);
            }
        }
        Expression::ConditionalExpression(conditional) => {
            write_root_names(&conditional.consequent, out);
            write_root_names(&conditional.alternate, out);
        }
        Expression::LogicalExpression(logical) => {
            write_root_names(&logical.left, out);
            write_root_names(&logical.right, out);
        }
        // A plain assignment evaluates to its right side, so a write through
        // its result targets what the right side holds. A logical one
        // evaluates to either side, exactly as collect_shared answers.
        Expression::AssignmentExpression(assign) => {
            use oxc_ast::ast::AssignmentOperator as Operator;
            let logical = matches!(
                assign.operator,
                Operator::LogicalAnd | Operator::LogicalOr | Operator::LogicalNullish
            );
            if logical {
                target_root_names(&assign.left, out);
            }
            if logical || assign.operator == Operator::Assign {
                write_root_names(&assign.right, out);
            }
        }
        _ => {}
    }
}

/// The roots a target's current value belongs to: the name itself for an
/// identifier, the receiver chain's root for a member.
pub(in crate::embedded::walk) fn target_root_names(
    target: &oxc_ast::ast::AssignmentTarget<'_>,
    out: &mut Vec<String>,
) {
    use oxc_ast::ast::SimpleAssignmentTarget as Simple;
    let Some(simple) = target.as_simple_assignment_target() else {
        return;
    };
    match simple {
        Simple::AssignmentTargetIdentifier(id) => out.push(id.name.to_string()),
        Simple::StaticMemberExpression(member) => write_root_names(&member.object, out),
        Simple::ComputedMemberExpression(member) => write_root_names(&member.object, out),
        _ => {}
    }
}
