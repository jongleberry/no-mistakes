use super::super::super::Collector;
use super::super::choices::{Choice, Choices};
use super::is_transparent_wrapper;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrayExpressionElement, Expression, IfStatement};
use oxc_ast::AstKind;
use oxc_semantic::NodeId;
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

fn expr_guard(parent: AstKind<'_>, child: Span) -> Option<Choice<'_>> {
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

fn if_guard<'ast>(stmt: &'ast IfStatement<'ast>, child: Span) -> Option<Choice<'ast>> {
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

fn stmt_guard(parent: AstKind<'_>, child: Span) -> Option<(Option<Choice<'_>>, Span)> {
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

fn is_non_empty_array(expr: &Expression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(expr), Expression::ArrayExpression(arr)
        if arr.elements.iter().any(|el| !matches!(el, ArrayExpressionElement::SpreadElement(_))))
}

fn passthrough_stmt_span(parent: AstKind<'_>, child: Span) -> Option<Span> {
    let ok = match parent {
        AstKind::BlockStatement(_) | AstKind::SwitchStatement(_) => true,
        AstKind::DoWhileStatement(s) => s.body.span() == child,
        AstKind::ForOfStatement(s) => s.body.span() == child && is_non_empty_array(&s.right),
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

impl<'ast> Collector<'_, 'ast> {
    fn enclosing_describe_call(
        &self,
        parents: &mut impl Iterator<Item = AstKind<'ast>>,
    ) -> Option<Span> {
        if !matches!(
            parents.next(),
            Some(AstKind::ArrowFunctionExpression(_) | AstKind::Function(_))
        ) {
            return None;
        }
        let Some(AstKind::CallExpression(call)) = parents.next() else {
            return None;
        };
        (self.bindings.call(&call.callee).is_some() || self.is_test_call(call)).then_some(call.span)
    }

    pub(in super::super::super) fn call_enclosing_choices(
        &self,
        call_node: NodeId,
    ) -> Choices<'ast> {
        let nodes = self.bindings.semantic.nodes();
        let mut child_span = nodes.kind(call_node).span();
        let (mut seen_expr_stmt, mut uncertain) = (false, false);
        let mut found = Vec::new();
        let mut parents = nodes.ancestor_kinds(call_node);
        while let Some(parent) = parents.next() {
            if is_transparent_wrapper(parent) {
                child_span = parent.span();
                continue;
            }
            if !seen_expr_stmt {
                if let AstKind::ExpressionStatement(stmt) = parent {
                    (seen_expr_stmt, child_span) = (true, stmt.span);
                    continue;
                }
                if let Some(choice) = expr_guard(parent, child_span) {
                    found.push(choice);
                    child_span = parent.span();
                    continue;
                }
                uncertain |=
                    matches!(parent, AstKind::LogicalExpression(l) if l.right.span() == child_span);
                break;
            }
            if let Some((choice, span)) = stmt_guard(parent, child_span) {
                found.extend(choice);
                child_span = span;
            } else if let Some(span) = passthrough_stmt_span(parent, child_span) {
                child_span = span;
            } else if matches!(parent, AstKind::SwitchCase(_) | AstKind::CatchClause(_))
                || matches!(parent, AstKind::ForInStatement(s) if s.body.span() == child_span)
                || matches!(parent, AstKind::ForOfStatement(s) if s.body.span() == child_span)
            {
                (uncertain, child_span) = (true, parent.span());
            } else if matches!(parent, AstKind::FunctionBody(_)) {
                let Some(span) = self.enclosing_describe_call(&mut parents) else {
                    break;
                };
                (seen_expr_stmt, child_span) = (false, span);
            } else {
                break;
            }
        }
        let mut choices = Choices::default();
        found.into_iter().rev().for_each(|c| choices.push(c));
        if uncertain {
            choices.mark_uncertain();
        }
        choices
    }
}
