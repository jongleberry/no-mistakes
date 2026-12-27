use crate::extract_helpers::static_string;
use crate::extract_visitor::QueueVisitor;
use oxc_ast::ast::{Expression, FunctionBody, Statement};
use oxc_syntax::operator::BinaryOperator;

/// Only the processor's entry statement dominates all its work. An imported
/// processor has no registration span here, so consider top-level functions too.
pub(crate) fn entry_guard(visitor: &QueueVisitor<'_>, body: &FunctionBody<'_>) -> Option<u32> {
    if !processor_body(visitor) {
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

fn processor_body(visitor: &QueueVisitor<'_>) -> bool {
    visitor.function_stack.len() == 1
        || visitor.active_processor == visitor.function_stack.last().copied()
}

// Follow a name different from every known comparison. A break resumes
// after the switch, whereas a return also rules out later common work.
#[derive(PartialEq)]
enum Flow {
    Next,
    Break,
    Exit,
    Process,
}

pub(crate) fn has_fallback(visitor: &QueueVisitor<'_>, body: &FunctionBody<'_>) -> bool {
    !visitor.job_frames.is_empty()
        && processor_body(visitor)
        && visitor.entry_guard.is_none()
        && flow(visitor, &body.statements) == Flow::Process
}

fn flow(visitor: &QueueVisitor<'_>, statements: &[Statement<'_>]) -> Flow {
    statements
        .iter()
        .map(|stmt| step(visitor, stmt))
        .find(|result| *result != Flow::Next)
        .unwrap_or(Flow::Next)
}

fn step(visitor: &QueueVisitor<'_>, stmt: &Statement<'_>) -> Flow {
    match stmt {
        Statement::BlockStatement(block) => flow(visitor, &block.body),
        Statement::IfStatement(branch) => {
            if matches!(branch.test.get_inner_expression(), Expression::BinaryExpression(test)
                if matches!(test.operator, BinaryOperator::Equality | BinaryOperator::StrictEquality)
                    && (visitor.tracks_job_name(&test.left) || visitor.tracks_job_name(&test.right)))
            {
                branch
                    .alternate
                    .as_ref()
                    .map_or(Flow::Next, |other| step(visitor, other))
            } else {
                // An unrelated condition can bypass the following statements.
                Flow::Exit
            }
        }
        Statement::SwitchStatement(switch) if visitor.tracks_job_name(&switch.discriminant) => {
            for case in switch.cases.iter().skip_while(|case| case.test.is_some()) {
                match flow(visitor, &case.consequent) {
                    Flow::Next => continue,
                    Flow::Break => break,
                    result => return result,
                }
            }
            Flow::Next
        }
        Statement::BreakStatement(_) => Flow::Break,
        Statement::ThrowStatement(_) => Flow::Exit,
        Statement::ReturnStatement(ret) => {
            if ret
                .argument
                .as_ref()
                .is_some_and(|expr| processes_data(visitor, expr))
            {
                Flow::Process
            } else {
                Flow::Exit
            }
        }
        Statement::ExpressionStatement(expr) if processes_data(visitor, &expr.expression) => {
            Flow::Process
        }
        _ => Flow::Next,
    }
}

fn processes_data(visitor: &QueueVisitor<'_>, expr: &Expression<'_>) -> bool {
    match expr.get_inner_expression() {
        Expression::AwaitExpression(wait) => processes_data(visitor, &wait.argument),
        Expression::CallExpression(call) => {
            if matches!(&call.callee, Expression::StaticMemberExpression(member)
                if matches!(&member.object, Expression::Identifier(id) if id.name == "console"))
            {
                return false;
            }
            call.arguments.iter().filter_map(|arg| arg.as_expression()).any(|value| {
                matches!(value.get_inner_expression(), Expression::StaticMemberExpression(member)
                    if member.property.name == "data" && visitor.tracks_job_object(&member.object))
            })
        }
        _ => false,
    }
}
