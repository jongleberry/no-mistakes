use crate::extract_helpers::static_string;
use crate::extract_visitor::QueueVisitor;
use oxc_ast::ast::{Expression, FunctionBody, Statement};
use oxc_syntax::operator::BinaryOperator;

/// Only the processor's entry statement dominates all its work. An imported
/// processor has no registration span here, so consider top-level functions too.
pub(crate) fn entry_guard(visitor: &QueueVisitor<'_>, body: &FunctionBody<'_>) -> Option<u32> {
    if visitor.function_stack.len() != 1
        && visitor.active_processor != visitor.function_stack.last().copied()
    {
        return None;
    }
    let (first, rest) = body.statements.split_first()?;
    let (start, mismatch) = inequality(first)?;
    // Consecutive filters do not describe a union of handled names.
    if rest.first().and_then(inequality).is_some() || !exits_without_work(visitor, mismatch) {
        return None;
    }
    Some(start)
}

fn inequality<'a, 'ast>(stmt: &'a Statement<'ast>) -> Option<(u32, &'a Statement<'ast>)> {
    let Statement::IfStatement(branch) = stmt else {
        return None;
    };
    let Expression::BinaryExpression(test) = branch.test.get_inner_expression() else {
        return None;
    };
    matches!(
        test.operator,
        BinaryOperator::Inequality | BinaryOperator::StrictInequality
    )
    .then_some((test.span.start, &branch.consequent))
}

fn exits_without_work(visitor: &QueueVisitor<'_>, stmt: &Statement<'_>) -> bool {
    match stmt {
        Statement::ReturnStatement(ret) => ret.argument.is_none(),
        Statement::ThrowStatement(throw) => match throw.argument.get_inner_expression() {
            Expression::NewExpression(new) => {
                global_error(visitor, &new.callee)
                    && new
                        .arguments
                        .iter()
                        .all(|arg| arg.as_expression().and_then(static_string).is_some())
            }
            other => static_string(other).is_some(),
        },
        Statement::BlockStatement(block) => {
            matches!(block.body.as_slice(), [only] if exits_without_work(visitor, only))
        }
        _ => false,
    }
}

fn global_error(visitor: &QueueVisitor<'_>, callee: &Expression<'_>) -> bool {
    let Expression::Identifier(id) = callee else {
        return false;
    };
    id.name == "Error"
        && visitor
            .scoping
            .zip(id.reference_id.get())
            .is_some_and(|(scope, reference)| scope.get_reference(reference).symbol_id().is_none())
}

// Only narrow newly supported imports when a name missing every comparison
// and case can leave the body without running other work. Local names retain
// their existing matching rules.
pub(crate) fn has_fallback(visitor: &QueueVisitor<'_>, body: &FunctionBody<'_>) -> bool {
    body.statements.iter().any(|stmt| match stmt {
        Statement::IfStatement(branch) => {
            !matches!(branch.test.get_inner_expression(), Expression::BinaryExpression(test)
                if matches!(test.operator, BinaryOperator::Equality | BinaryOperator::StrictEquality)
                    && (visitor.tracks_job_name(&test.left) || visitor.tracks_job_name(&test.right)))
                || branch.alternate.as_ref().is_some_and(|alt| !exits_without_work(visitor, alt))
        }
        Statement::SwitchStatement(switch) => {
            !visitor.tracks_job_name(&switch.discriminant)
                || switch.cases.iter().any(|case| {
                    case.test.is_none()
                        && !matches!(case.consequent.as_slice(), [only]
                            if exits_without_work(visitor, only) || matches!(only, Statement::BreakStatement(_)))
                })
        }
        _ => !exits_without_work(visitor, stmt),
    })
}
