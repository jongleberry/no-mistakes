use super::super::super::Collector;
use super::super::choices::{Choice, Choices};
use super::is_transparent_wrapper;
use oxc_ast::ast::{IfStatement, TryStatement};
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
    } else if stmt
        .alternate
        .as_ref()
        .is_some_and(|alt| alt.span() == child)
    {
        Some(Choice::new(&stmt.test, false))
    } else {
        None
    }
}

pub(in super::super) fn write_guard<'ast>(
    parents: impl Iterator<Item = AstKind<'ast>>,
    write_span: Span,
) -> WriteGuard<'ast> {
    let mut child_span = write_span;
    let mut guard: Option<Choice<'ast>> = None;
    let mut seen_expr_stmt = false;
    for parent in parents {
        if is_transparent_wrapper(parent) {
            child_span = parent.span();
            continue;
        }
        if !seen_expr_stmt {
            if let AstKind::ExpressionStatement(stmt) = parent {
                seen_expr_stmt = true;
                child_span = stmt.span;
                continue;
            }
            let Some(choice) = expr_guard(parent, child_span) else {
                return WriteGuard::Complex;
            };
            if !record_guard(&mut guard, choice) {
                return WriteGuard::Complex;
            }
            child_span = parent.span();
            continue;
        }
        match parent {
            AstKind::BlockStatement(block) => child_span = block.span,
            AstKind::IfStatement(stmt) => {
                let Some(choice) = if_guard(stmt, child_span) else {
                    return WriteGuard::Complex;
                };
                if !record_guard(&mut guard, choice) {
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

fn try_passthrough_span(stmt: &TryStatement<'_>, child: Span) -> Option<Span> {
    (stmt.block.span == child || stmt.finalizer.as_ref().is_some_and(|fin| fin.span == child))
        .then_some(stmt.span)
}

impl<'ast> Collector<'_, 'ast> {
    fn enclosing_describe_call(
        &self,
        parents: &mut impl Iterator<Item = AstKind<'ast>>,
    ) -> Option<Span> {
        let Some(AstKind::ArrowFunctionExpression(_) | AstKind::Function(_)) = parents.next()
        else {
            return None;
        };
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
        let mut seen_expr_stmt = false;
        let mut found = Vec::new();
        let mut parents = nodes.ancestor_kinds(call_node);
        while let Some(parent) = parents.next() {
            if is_transparent_wrapper(parent) {
                child_span = parent.span();
                continue;
            }
            if !seen_expr_stmt {
                if let AstKind::ExpressionStatement(stmt) = parent {
                    seen_expr_stmt = true;
                    child_span = stmt.span;
                    continue;
                }
                if let Some(choice) = expr_guard(parent, child_span) {
                    found.push(choice);
                    child_span = parent.span();
                    continue;
                }
                break;
            }
            match parent {
                AstKind::BlockStatement(block) => child_span = block.span,
                AstKind::IfStatement(stmt) => {
                    let Some(choice) = if_guard(stmt, child_span) else {
                        break;
                    };
                    found.push(choice);
                    child_span = stmt.span;
                }
                AstKind::TryStatement(stmt) => {
                    let Some(span) = try_passthrough_span(stmt, child_span) else {
                        break;
                    };
                    child_span = span;
                }
                AstKind::FunctionBody(_) => {
                    let Some(span) = self.enclosing_describe_call(&mut parents) else {
                        break;
                    };
                    seen_expr_stmt = false;
                    child_span = span;
                }
                _ => break,
            }
        }
        let mut choices = Choices::default();
        for choice in found.into_iter().rev() {
            choices.push(choice);
        }
        choices
    }
}
