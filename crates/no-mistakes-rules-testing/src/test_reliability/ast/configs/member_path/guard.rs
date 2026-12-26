use super::super::choices::Choice;
use super::is_transparent_wrapper;
use oxc_ast::ast::IfStatement;
use oxc_ast::AstKind;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::LogicalOperator;

#[derive(Clone, Copy)]
pub(in super::super) enum WriteGuard<'ast> {
    Unconditional,
    Guarded(Choice<'ast>),
    Complex,
}

fn record_guard<'ast>(slot: &mut Option<Choice<'ast>>, choice: Choice<'ast>) -> bool {
    if slot.is_some() {
        return false;
    }
    *slot = Some(choice);
    true
}

pub(super) fn expr_guard(parent: AstKind<'_>, child: Span) -> Option<Choice<'_>> {
    match parent {
        AstKind::LogicalExpression(log) if log.right.span() == child => match log.operator {
            LogicalOperator::And => Some(Choice::new(&log.left, true)),
            LogicalOperator::Or => Some(Choice::new(&log.left, false)),
            LogicalOperator::Coalesce => None,
        },
        AstKind::ConditionalExpression(cond) if cond.consequent.span() == child => {
            Some(Choice::new(&cond.test, true))
        }
        AstKind::ConditionalExpression(cond) if cond.alternate.span() == child => {
            Some(Choice::new(&cond.test, false))
        }
        _ => None,
    }
}

pub(super) fn if_guard<'ast>(stmt: &'ast IfStatement<'ast>, child: Span) -> Option<Choice<'ast>> {
    if stmt.consequent.span() == child {
        Some(Choice::new(&stmt.test, true))
    } else {
        stmt.alternate
            .as_ref()
            .filter(|alt| alt.span() == child)
            .map(|_| Choice::new(&stmt.test, false))
    }
}

pub(in super::super) fn write_guard<'ast>(
    parents: impl Iterator<Item = AstKind<'ast>>,
    write_span: Span,
) -> WriteGuard<'ast> {
    let (mut child_span, mut guard, mut seen_expr_stmt) = (write_span, None, false);
    for parent in parents {
        if is_transparent_wrapper(parent) {
            child_span = parent.span();
            continue;
        }
        if !seen_expr_stmt {
            if let AstKind::ExpressionStatement(stmt) = parent {
                (seen_expr_stmt, child_span) = (true, stmt.span);
                continue;
            }
            if expr_guard(parent, child_span).is_none_or(|c| !record_guard(&mut guard, c)) {
                return WriteGuard::Complex;
            }
            child_span = parent.span();
            continue;
        }
        match parent {
            AstKind::BlockStatement(block) => child_span = block.span,
            AstKind::IfStatement(stmt) => {
                if if_guard(stmt, child_span).is_none_or(|c| !record_guard(&mut guard, c)) {
                    return WriteGuard::Complex;
                }
                child_span = stmt.span;
            }
            AstKind::Program(_) | AstKind::FunctionBody(_) => {
                return guard.map_or(WriteGuard::Unconditional, WriteGuard::Guarded);
            }
            _ => return WriteGuard::Complex,
        }
    }
    WriteGuard::Complex
}
