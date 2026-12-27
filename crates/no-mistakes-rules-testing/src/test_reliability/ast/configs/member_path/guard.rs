use super::super::choices::Choice;
use super::super::constants::ReadConstants;
use super::is_transparent_wrapper;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrayExpressionElement, Expression, IfStatement, Statement};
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

pub(super) fn stmt_guard(parent: AstKind<'_>, child: Span) -> Option<(Option<Choice<'_>>, Span)> {
    match parent {
        AstKind::IfStatement(s) => if_guard(s, child).map(|c| (Some(c), s.span)),
        AstKind::WhileStatement(s) if s.body.span() == child => {
            Some((Some(Choice::new(&s.test, true)), s.span))
        }
        AstKind::ForStatement(s) if s.body.span() == child => {
            Some((s.test.as_ref().map(|t| Choice::new(t, true)), s.span))
        }
        _ => None,
    }
}

pub(super) fn is_empty_array(expr: &Expression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(expr), Expression::ArrayExpression(arr) if arr.elements.is_empty())
}

fn is_non_empty_array(expr: &Expression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(expr), Expression::ArrayExpression(arr)
        if arr.elements.iter().any(|el| !matches!(el, ArrayExpressionElement::SpreadElement(_))))
}

pub(super) fn passthrough_stmt_span(parent: AstKind<'_>, child: Span) -> Option<Span> {
    let ok = match parent {
        AstKind::SwitchStatement(_) => true,
        AstKind::DoWhileStatement(s) => s.body.span() == child,
        AstKind::ForOfStatement(s) => s.body.span() == child && is_non_empty_array(&s.right),
        AstKind::ForStatement(s) => s.init.as_ref().is_some_and(|i| i.span() == child),
        AstKind::LabeledStatement(s) => s.body.span() == child,
        AstKind::TryStatement(s) => {
            s.block.span == child
                || s.handler.as_ref().is_some_and(|h| h.span == child)
                || s.finalizer.as_ref().is_some_and(|f| f.span == child)
        }
        _ => false,
    };
    ok.then_some(parent.span())
}

pub(super) fn has_prior_exit(rc: &ReadConstants<'_>, stmts: &[Statement<'_>], child: Span) -> bool {
    if stmts.is_empty() {
        return false;
    }
    let first = rc.cached_first_exit(stmts.as_ptr().addr(), || {
        stmts
            .iter()
            .find(|s| stmt_may_exit(rc, s, false, false))
            .map(|s| s.span().start)
    });
    first.is_some_and(|start| start < child.start)
}

pub(super) fn stmt_may_exit_cached(rc: &ReadConstants<'_>, stmt: &Statement<'_>) -> bool {
    stmt_may_exit(rc, stmt, false, false)
}

fn stmt_may_exit(rc: &ReadConstants<'_>, stmt: &Statement<'_>, lp: bool, sw: bool) -> bool {
    let tag = 1 + (u8::from(lp) << 1) + u8::from(sw);
    rc.cached_stmt_exit(std::ptr::from_ref(stmt).addr(), tag, || {
        rc.record_exit_stmt_visit();
        let any = |list: &[Statement<'_>], l, s| list.iter().any(|st| stmt_may_exit(rc, st, l, s));
        match stmt {
            Statement::ReturnStatement(_) | Statement::ThrowStatement(_) => true,
            Statement::BreakStatement(b) => b.label.is_some() || (!lp && !sw),
            Statement::ContinueStatement(c) => c.label.is_some() || !lp,
            Statement::BlockStatement(b) => any(&b.body, lp, sw),
            Statement::IfStatement(s) => {
                stmt_may_exit(rc, &s.consequent, lp, sw)
                    || s.alternate
                        .as_ref()
                        .is_some_and(|a| stmt_may_exit(rc, a, lp, sw))
            }
            Statement::LabeledStatement(s) => stmt_may_exit(rc, &s.body, lp, sw),
            Statement::SwitchStatement(s) => s.cases.iter().any(|c| any(&c.consequent, lp, true)),
            Statement::TryStatement(s) => {
                any(&s.block.body, lp, sw)
                    || s.handler
                        .as_ref()
                        .is_some_and(|h| any(&h.body.body, lp, sw))
                    || s.finalizer.as_ref().is_some_and(|f| any(&f.body, lp, sw))
            }
            Statement::WhileStatement(s) => stmt_may_exit(rc, &s.body, true, sw),
            Statement::DoWhileStatement(s) => stmt_may_exit(rc, &s.body, true, sw),
            Statement::ForStatement(s) => stmt_may_exit(rc, &s.body, true, sw),
            Statement::ForInStatement(s) => stmt_may_exit(rc, &s.body, true, sw),
            Statement::ForOfStatement(s) => stmt_may_exit(rc, &s.body, true, sw),
            _ => false,
        }
    })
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
