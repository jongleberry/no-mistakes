use super::{processor_body, BinaryOperator, Expression, FunctionBody, QueueVisitor, Statement};
use oxc_span::GetSpan;

// Follow a name different from every known comparison. A break resumes
// after the switch, whereas a return also rules out later common work.
#[derive(PartialEq)]
enum Flow {
    Next,
    Break,
    Exit,
    Process,
    Unknown,
}

pub(crate) fn has_fallback(visitor: &mut QueueVisitor<'_>, body: &FunctionBody<'_>) -> bool {
    if visitor.job_frames.is_empty() || !processor_body(visitor) || visitor.entry_guard.is_some() {
        return false;
    }
    // A payload binding prepared before dispatch may serve only a named arm.
    let start = body
        .statements
        .iter()
        .take_while(|stmt| {
            matches!(
                stmt,
                Statement::VariableDeclaration(_) | Statement::FunctionDeclaration(_)
            )
        })
        .count();
    match flow(visitor, &body.statements[start..]) {
        Flow::Process => true,
        Flow::Unknown => {
            if visitor
                .function_stack
                .last()
                .is_some_and(|id| visitor.dispatch_scopes.contains(id))
            {
                super::super::mark_uncertain(visitor);
            }
            false
        }
        _ => false,
    }
}

fn reads_data(visitor: &QueueVisitor<'_>, node: &impl GetSpan) -> bool {
    let span = node.span();
    visitor
        .workers
        .payload_reads
        .range(span.start..span.end)
        .any(|(_, owner)| owner.as_ref() == visitor.function_stack.last())
}

fn flow(visitor: &QueueVisitor<'_>, statements: &[Statement<'_>]) -> Flow {
    statements
        .iter()
        .map(|stmt| step(visitor, stmt))
        .find(|result| *result != Flow::Next)
        .unwrap_or(Flow::Next)
}

// A conditional payload read does not prove that every other name reaches it.
fn conditional_read(visitor: &QueueVisitor<'_>, value: &Expression<'_>) -> bool {
    match value.get_inner_expression() {
        Expression::LogicalExpression(expr) => {
            !reads_data(visitor, &expr.left) && reads_data(visitor, &expr.right)
        }
        Expression::ConditionalExpression(expr) => {
            !reads_data(visitor, &expr.test)
                && reads_data(visitor, &expr.consequent) != reads_data(visitor, &expr.alternate)
        }
        Expression::AwaitExpression(expr) => conditional_read(visitor, &expr.argument),
        _ => false,
    }
}

fn name_filter(visitor: &QueueVisitor<'_>, test: &Expression<'_>) -> bool {
    match test.get_inner_expression() {
        Expression::LogicalExpression(expr)
            if expr.operator == oxc_syntax::operator::LogicalOperator::Or =>
        {
            name_filter(visitor, &expr.left) && name_filter(visitor, &expr.right)
        }
        Expression::BinaryExpression(expr) => {
            matches!(
                expr.operator,
                BinaryOperator::Equality | BinaryOperator::StrictEquality
            ) && (visitor.tracks_job_name(&expr.left) || visitor.tracks_job_name(&expr.right))
        }
        _ => false,
    }
}

fn step(visitor: &QueueVisitor<'_>, stmt: &Statement<'_>) -> Flow {
    match stmt {
        Statement::BlockStatement(block) => flow(visitor, &block.body),
        Statement::IfStatement(branch) => {
            if name_filter(visitor, &branch.test) {
                branch
                    .alternate
                    .as_ref()
                    .map_or(Flow::Next, |other| step(visitor, other))
            } else {
                let yes = step(visitor, &branch.consequent);
                let no = branch
                    .alternate
                    .as_ref()
                    .map_or(Flow::Next, |other| step(visitor, other));
                if reads_data(visitor, &branch.test) {
                    Flow::Process
                } else if yes == no {
                    yes
                } else {
                    Flow::Unknown
                }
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
        Statement::TryStatement(attempt) => {
            let body = flow(visitor, &attempt.block.body);
            if body == Flow::Process {
                return body;
            }
            if let Some(finally) = &attempt.finalizer {
                let result = flow(visitor, &finally.body);
                if result != Flow::Next {
                    return result;
                }
            }
            if let Some(handler) = &attempt.handler {
                if flow(visitor, &handler.body.body) != body {
                    return Flow::Unknown;
                }
            }
            body
        }
        Statement::ReturnStatement(ret)
            if ret
                .argument
                .as_ref()
                .is_some_and(|arg| conditional_read(visitor, arg)) =>
        {
            Flow::Unknown
        }
        Statement::ExpressionStatement(expr) if conditional_read(visitor, &expr.expression) => {
            Flow::Unknown
        }
        Statement::ExpressionStatement(expr)
            if matches!(expr.expression.get_inner_expression(),
            Expression::CallExpression(call) if matches!(&call.callee,
                Expression::StaticMemberExpression(member) if member.object.is_specific_id("console") && member.property.name == "log")) =>
        {
            Flow::Next
        }
        Statement::FunctionDeclaration(_) | Statement::ClassDeclaration(_) => Flow::Next,
        Statement::ForOfStatement(loop_stmt) if reads_data(visitor, &loop_stmt.right) => {
            Flow::Process
        }
        Statement::ForOfStatement(_)
        | Statement::ForStatement(_)
        | Statement::ForInStatement(_)
        | Statement::WhileStatement(_)
        | Statement::DoWhileStatement(_)
        | Statement::SwitchStatement(_)
        | Statement::LabeledStatement(_) => Flow::Unknown,
        _ if reads_data(visitor, stmt) => Flow::Process,
        Statement::ReturnStatement(_) => Flow::Exit,
        _ => Flow::Next,
    }
}
