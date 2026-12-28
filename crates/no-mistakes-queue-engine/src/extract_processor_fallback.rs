//! Follow a name outside the literal dispatch set. A reachable call that
//! consumes the job's payload is evidence of work. An exit, a log, or an
//! unknown branch is not.
use super::QueueVisitor;
use oxc_ast::ast::{Expression, FunctionBody, Statement};
use oxc_syntax::operator::BinaryOperator;

#[derive(PartialEq)]
enum Flow {
    Next,
    Break,
    Stop,
    Work,
}

pub(super) fn processes_other_names(visitor: &QueueVisitor<'_>, body: &FunctionBody<'_>) -> bool {
    visitor.entry_guard.is_none()
        && visitor.dispatch_fallback
        && body.statements.iter().any(|stmt| {
            matches!(
                stmt,
                Statement::IfStatement(_) | Statement::SwitchStatement(_)
            )
        })
        && sequence(visitor, &body.statements) == Flow::Work
}

fn sequence(visitor: &QueueVisitor<'_>, list: &[Statement<'_>]) -> Flow {
    for stmt in list {
        let flow = statement(visitor, stmt);
        if flow != Flow::Next {
            return flow;
        }
    }
    Flow::Next
}

fn statement(visitor: &QueueVisitor<'_>, stmt: &Statement<'_>) -> Flow {
    match stmt {
        Statement::IfStatement(branch) => {
            let Expression::BinaryExpression(test) = branch.test.get_inner_expression() else {
                return Flow::Stop;
            };
            if !matches!(
                test.operator,
                BinaryOperator::Equality | BinaryOperator::StrictEquality
            ) || !(visitor.tracks_job_name(&test.left) || visitor.tracks_job_name(&test.right))
            {
                return Flow::Stop;
            }
            branch
                .alternate
                .as_ref()
                .map_or(Flow::Next, |alt| statement(visitor, alt))
        }
        Statement::SwitchStatement(switch) if visitor.tracks_job_name(&switch.discriminant) => {
            let Some(default) = switch.cases.iter().position(|case| case.test.is_none()) else {
                return Flow::Next;
            };
            // Enter at default and follow fallthrough until a jump.
            for case in &switch.cases[default..] {
                match sequence(visitor, &case.consequent) {
                    Flow::Next => {}
                    Flow::Break => break,
                    exit => return exit,
                }
            }
            Flow::Next
        }
        Statement::BlockStatement(block) => sequence(visitor, &block.body),
        Statement::BreakStatement(b) if b.label.is_none() => Flow::Break,
        Statement::ExpressionStatement(expr) => {
            if processes(visitor, &expr.expression) {
                Flow::Work
            } else {
                Flow::Next
            }
        }
        Statement::ReturnStatement(ret)
            if ret
                .argument
                .as_ref()
                .is_some_and(|expr| processes(visitor, expr)) =>
        {
            Flow::Work
        }
        Statement::EmptyStatement(_) => Flow::Next,
        _ => Flow::Stop,
    }
}

fn processes(visitor: &QueueVisitor<'_>, expr: &Expression<'_>) -> bool {
    match expr.get_inner_expression() {
        Expression::AwaitExpression(wait) => processes(visitor, &wait.argument),
        Expression::CallExpression(call) => {
            if matches!(call.callee.get_inner_expression(), Expression::StaticMemberExpression(member)
                if matches!(&member.object, Expression::Identifier(id) if id.name == "console"))
            {
                return false;
            }
            call.arguments
                .iter()
                .filter_map(|arg| arg.as_expression())
                .any(|arg| {
                    matches!(arg.get_inner_expression(), Expression::StaticMemberExpression(member)
                    if member.property.name == "data" && visitor.tracks_job_object(&member.object))
                })
        }
        _ => false,
    }
}
