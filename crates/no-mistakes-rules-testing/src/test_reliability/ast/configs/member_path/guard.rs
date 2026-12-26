use super::super::choices::Choice;
use super::is_transparent_wrapper;
use oxc_ast::AstKind;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::LogicalOperator;

#[derive(Clone, Copy)]
pub(in super::super) enum WriteGuard<'ast> {
    Unconditional,
    Guarded(Choice<'ast>),
    Complex,
}

pub(in super::super) fn write_guard<'ast>(
    parents: impl Iterator<Item = AstKind<'ast>>,
    write_span: Span,
) -> WriteGuard<'ast> {
    let mut child_span = write_span;
    let mut guard: Option<Choice<'ast>> = None;
    let mut seen_expr_stmt = false;
    let mut set_guard = |choice: Choice<'ast>| {
        if guard.is_some() {
            return false;
        }
        guard = Some(choice);
        true
    };
    for parent in parents {
        if is_transparent_wrapper(parent) {
            child_span = parent.span();
            continue;
        }
        match parent {
            AstKind::LogicalExpression(log)
                if !seen_expr_stmt && log.right.span() == child_span =>
            {
                let choice = match log.operator {
                    LogicalOperator::And => Choice::new(&log.left, true),
                    LogicalOperator::Or => Choice::new(&log.left, false),
                    LogicalOperator::Coalesce => return WriteGuard::Complex,
                };
                if !set_guard(choice) {
                    return WriteGuard::Complex;
                }
                child_span = log.span;
            }
            AstKind::ConditionalExpression(cond) if !seen_expr_stmt => {
                let choice = if cond.consequent.span() == child_span {
                    Choice::new(&cond.test, true)
                } else if cond.alternate.span() == child_span {
                    Choice::new(&cond.test, false)
                } else {
                    return WriteGuard::Complex;
                };
                if !set_guard(choice) {
                    return WriteGuard::Complex;
                }
                child_span = cond.span;
            }
            AstKind::ExpressionStatement(stmt) if !seen_expr_stmt => {
                seen_expr_stmt = true;
                child_span = stmt.span;
            }
            AstKind::BlockStatement(block) if seen_expr_stmt => {
                child_span = block.span;
            }
            AstKind::IfStatement(stmt) if seen_expr_stmt => {
                let choice = if stmt.consequent.span() == child_span {
                    Choice::new(&stmt.test, true)
                } else if stmt
                    .alternate
                    .as_ref()
                    .is_some_and(|alt| alt.span() == child_span)
                {
                    Choice::new(&stmt.test, false)
                } else {
                    return WriteGuard::Complex;
                };
                if !set_guard(choice) {
                    return WriteGuard::Complex;
                }
                child_span = stmt.span;
            }
            AstKind::Program(_) | AstKind::FunctionBody(_) if seen_expr_stmt => {
                return guard.map_or(WriteGuard::Unconditional, WriteGuard::Guarded);
            }
            _ => return WriteGuard::Complex,
        }
    }
    WriteGuard::Complex
}
