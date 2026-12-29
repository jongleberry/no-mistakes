use crate::extract_helpers::static_string;
use crate::extract_visitor::QueueVisitor;
use oxc_ast::ast::{Expression, FunctionBody, Statement};
use oxc_span::GetSpan;
use oxc_syntax::operator::BinaryOperator;

/// Only the processor's entry statement dominates all its work. An imported
/// processor has no registration span here, so consider top-level functions too.
pub(crate) fn entry_guard(visitor: &QueueVisitor<'_>, body: &FunctionBody<'_>) -> Option<u32> {
    if !processor_body(visitor) {
        return None;
    }
    let (first, rest) = body.statements.split_first()?;
    let (start, mismatch) = inequality(visitor, first)?;
    // Consecutive filters do not describe a union of handled names.
    if rest
        .first()
        .and_then(|stmt| inequality(visitor, stmt))
        .is_some()
        || !exits_without_work(visitor, mismatch)
    {
        return None;
    }
    Some(start)
}

fn inequality<'a, 'ast>(
    visitor: &QueueVisitor<'_>,
    stmt: &'a Statement<'ast>,
) -> Option<(u32, &'a Statement<'ast>)> {
    let Statement::IfStatement(branch) = stmt else {
        return None;
    };
    let Expression::BinaryExpression(test) = branch.test.get_inner_expression() else {
        return None;
    };
    if !visitor.tracks_job_name(&test.left) && !visitor.tracks_job_name(&test.right) {
        return None;
    }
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
                        .all(|arg| arg.as_expression().is_some_and(|arg| message(visitor, arg)))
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

fn processor_body(visitor: &QueueVisitor<'_>) -> bool {
    visitor.function_stack.len() == 1
        || visitor.active_processor == visitor.function_stack.last().copied()
        || visitor.processor_consts.delegated == visitor.function_stack.last().copied()
}

fn message(visitor: &QueueVisitor<'_>, expr: &Expression<'_>) -> bool {
    let expr = expr.get_inner_expression();
    static_string(expr).is_some()
        || visitor.tracks_job_name(expr)
        || match expr {
            Expression::BinaryExpression(sum) if sum.operator == BinaryOperator::Addition => {
                message(visitor, &sum.left) && message(visitor, &sum.right)
            }
            Expression::TemplateLiteral(template) => template
                .expressions
                .iter()
                .all(|part| message(visitor, part)),
            _ => false,
        }
}

pub(crate) fn note_throw(visitor: &mut QueueVisitor<'_>, expr: &Expression<'_>) {
    if let Expression::NewExpression(new) = expr.get_inner_expression() {
        if global_error(visitor, &new.callee) {
            for arg in new.arguments.iter().filter_map(|arg| arg.as_expression()) {
                if message(visitor, arg) {
                    observe_message(visitor, arg);
                }
            }
        }
    }
}

fn observe_message(visitor: &mut QueueVisitor<'_>, expr: &Expression<'_>) {
    let expr = expr.get_inner_expression();
    if visitor.tracks_job_name(expr) {
        visitor.workers.observations.insert(expr.span().start);
    } else if let Expression::BinaryExpression(sum) = expr {
        observe_message(visitor, &sum.left);
        observe_message(visitor, &sum.right);
    } else if let Expression::TemplateLiteral(template) = expr {
        for part in &template.expressions {
            observe_message(visitor, part);
        }
    }
}

#[path = "extract_processor_flow.rs"]
mod flow;
pub(crate) use flow::has_fallback;
