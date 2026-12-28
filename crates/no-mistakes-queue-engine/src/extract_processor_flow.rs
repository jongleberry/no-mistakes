use super::{processor_body, BinaryOperator, Expression, FunctionBody, QueueVisitor, Statement};
use crate::extract_processor::work::uses_payload;
#[path = "extract_processor_expression.rs"]
mod evaluation;
use evaluation::expression;

// Follow a name different from every known comparison. A break resumes
// after the switch, whereas a return also rules out later common work.
#[derive(Clone, Copy, PartialEq)]
enum Flow {
    Next,
    Break,
    Exit,
    MayExit,
    Process,
    Unknown,
}

pub(crate) fn has_fallback(visitor: &mut QueueVisitor<'_>, body: &FunctionBody<'_>) -> bool {
    if visitor.job_frames.is_empty() || !processor_body(visitor) || visitor.entry_guard.is_some() {
        return false;
    }
    match flow(visitor, &body.statements) {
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

fn flow(visitor: &QueueVisitor<'_>, statements: &[Statement<'_>]) -> Flow {
    let mut pending = Flow::Next;
    for stmt in statements {
        match step(visitor, stmt) {
            Flow::Next => {}
            Flow::MayExit => pending = Flow::MayExit,
            Flow::Exit => return Flow::Exit,
            _ if pending == Flow::MayExit => return Flow::Unknown,
            result => return result,
        }
    }
    pending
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
            let test = expression(visitor, &branch.test, Flow::Next);
            if test != Flow::Next {
                return test;
            }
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
                if yes == no {
                    yes
                } else if matches!(
                    (yes, no),
                    (Flow::Exit, Flow::Next) | (Flow::Next, Flow::Exit)
                ) {
                    Flow::MayExit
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
                    Flow::MayExit => return Flow::Unknown,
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
        Statement::ReturnStatement(ret) => ret
            .argument
            .as_ref()
            .map_or(Flow::Exit, |arg| expression(visitor, arg, Flow::Exit)),
        Statement::ExpressionStatement(expr) => expression(visitor, &expr.expression, Flow::Next),
        Statement::VariableDeclaration(vars) => vars
            .declarations
            .iter()
            .filter_map(|decl| decl.init.as_ref())
            .map(|init| expression(visitor, init, Flow::Next))
            .find(|effect| *effect != Flow::Next)
            .unwrap_or(Flow::Next),
        Statement::ForOfStatement(loop_stmt)
            if uses_payload(visitor, &loop_stmt.right)
                && step(visitor, &loop_stmt.body) == Flow::Process =>
        {
            Flow::Process
        }
        Statement::ForOfStatement(_)
        | Statement::ForStatement(_)
        | Statement::ForInStatement(_)
        | Statement::WhileStatement(_)
        | Statement::DoWhileStatement(_)
        | Statement::SwitchStatement(_)
        | Statement::LabeledStatement(_) => Flow::Unknown,
        _ => Flow::Next,
    }
}
