use super::super::super::Collector;
use super::super::choices::Choices;
use super::guard::{has_prior_exit, passthrough_stmt_span, stmt_guard};
use super::is_transparent_wrapper;
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use rustc_hash::FxHashSet;

mod named;
mod step;
use step::{step_expr, ExprStep};

pub(super) enum FnBoundary {
    Continue(Span),
    Jump(NodeId),
    Uncertain,
    Stop,
}

impl<'ast> Collector<'_, 'ast> {
    fn enclosing_describe_after_fn(
        &self,
        fn_id: NodeId,
        parents: &mut impl Iterator<Item = NodeId>,
        visited: &mut FxHashSet<SymbolId>,
    ) -> FnBoundary {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(fn_id).span();
        for parent_id in parents {
            let parent = nodes.kind(parent_id);
            if is_transparent_wrapper(parent) {
                span = parent.span();
                continue;
            }
            return match parent {
                AstKind::CallExpression(call) => {
                    if (!call.optional && call.callee.span() == span)
                        || self.bindings.call(&call.callee).is_some()
                        || self.is_test_call(call)
                    {
                        FnBoundary::Continue(call.span)
                    } else {
                        FnBoundary::Uncertain
                    }
                }
                _ => self.named_fn_boundary(fn_id, visited),
            };
        }
        self.named_fn_boundary(fn_id, visited)
    }

    fn enclosing_describe_call(
        &self,
        parents: &mut impl Iterator<Item = NodeId>,
        visited: &mut FxHashSet<SymbolId>,
    ) -> FnBoundary {
        let nodes = self.bindings.semantic.nodes();
        match parents.next() {
            Some(fn_id)
                if matches!(
                    nodes.kind(fn_id),
                    AstKind::ArrowFunctionExpression(_) | AstKind::Function(_)
                ) =>
            {
                self.enclosing_describe_after_fn(fn_id, parents, visited)
            }
            _ => FnBoundary::Stop,
        }
    }

    pub(in super::super::super) fn call_enclosing_choices(
        &self,
        call_node: NodeId,
    ) -> Choices<'ast> {
        let mut visited = FxHashSet::default();
        self.call_enclosing_choices_inner(call_node, &mut visited)
    }

    pub(super) fn call_enclosing_choices_inner(
        &self,
        call_node: NodeId,
        visited: &mut FxHashSet<SymbolId>,
    ) -> Choices<'ast> {
        let nodes = self.bindings.semantic.nodes();
        let mut child_span = nodes.kind(call_node).span();
        let (mut seen_expr_stmt, mut uncertain) = (false, false);
        let mut found = Vec::new();
        let mut jumped = FxHashSet::default();
        jumped.insert(call_node);
        let mut parents = nodes.ancestor_ids(call_node);
        while let Some(parent_id) = parents.next() {
            let parent = nodes.kind(parent_id);
            if !seen_expr_stmt && matches!(parent, AstKind::ChainExpression(_)) {
                uncertain = true;
                break;
            }
            if is_transparent_wrapper(parent) {
                child_span = parent.span();
                continue;
            }
            if !seen_expr_stmt {
                let b = match parent {
                    AstKind::ArrowFunctionExpression(a) if a.is_expression() => {
                        Some(self.enclosing_describe_after_fn(parent_id, &mut parents, visited))
                    }
                    AstKind::FunctionBody(_) => {
                        Some(self.enclosing_describe_call(&mut parents, visited))
                    }
                    _ => None,
                };
                if let Some(b) = b {
                    match b {
                        FnBoundary::Continue(span) => child_span = span,
                        FnBoundary::Jump(next) => {
                            if !jumped.insert(next) {
                                uncertain = true;
                                break;
                            }
                            (seen_expr_stmt, child_span) = (false, nodes.kind(next).span());
                            parents = nodes.ancestor_ids(next);
                        }
                        FnBoundary::Uncertain => {
                            uncertain = true;
                            break;
                        }
                        FnBoundary::Stop => break,
                    }
                    continue;
                }
                match step_expr(&self.read_constants, parent, child_span) {
                    ExprStep::Stmt(span, exit) => {
                        uncertain |= exit;
                        (seen_expr_stmt, child_span) = (true, span);
                    }
                    ExprStep::Guard(choice, span) => {
                        found.push(choice);
                        child_span = span;
                    }
                    ExprStep::Pass(span) => child_span = span,
                    ExprStep::Uncertain => {
                        uncertain = true;
                        break;
                    }
                }
                continue;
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
            } else if let AstKind::BlockStatement(b) = parent {
                if has_prior_exit(&self.read_constants, &b.body, child_span) {
                    uncertain = true;
                }
                child_span = b.span;
            } else if let AstKind::FunctionBody(b) = parent {
                if has_prior_exit(&self.read_constants, &b.statements, child_span) {
                    uncertain = true;
                }
                match self.enclosing_describe_call(&mut parents, visited) {
                    FnBoundary::Continue(span) => (seen_expr_stmt, child_span) = (false, span),
                    FnBoundary::Jump(next) => {
                        if !jumped.insert(next) {
                            uncertain = true;
                            break;
                        }
                        (seen_expr_stmt, child_span) = (false, nodes.kind(next).span());
                        parents = nodes.ancestor_ids(next);
                    }
                    FnBoundary::Uncertain => {
                        uncertain = true;
                        break;
                    }
                    FnBoundary::Stop => break,
                }
            } else if let AstKind::Program(p) = parent {
                if has_prior_exit(&self.read_constants, &p.body, child_span) {
                    uncertain = true;
                }
                break;
            } else {
                uncertain = true;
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
