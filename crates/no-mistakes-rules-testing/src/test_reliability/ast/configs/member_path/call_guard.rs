use super::super::super::Collector;
use super::super::choices::Choices;
use super::guard::{has_prior_exit, is_empty_array, passthrough_stmt_span};
use super::is_transparent_wrapper;
use oxc_ast::AstKind;
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

mod named;
mod search;
use search::{impossible_choices, uncertain_choices, BoundarySearch};
mod step;
use step::{step_expr, ExprStep};

pub(super) enum FnBoundary {
    Continue(Span),
    Jump(NodeId),
    Uncertain,
    Stop,
}

impl<'ast> Collector<'_, 'ast> {
    pub(in super::super::super) fn call_enclosing_choices(
        &self,
        call_node: NodeId,
    ) -> Choices<'ast> {
        self.call_enclosing_choices_inner(call_node, &mut BoundarySearch::new())
    }

    fn call_enclosing_choices_inner(
        &self,
        call_node: NodeId,
        search: &mut BoundarySearch<'ast>,
    ) -> Choices<'ast> {
        if let Some(&anc) = search.active_calls.get(&call_node) {
            search.min_back = search.min_back.min(anc);
            return uncertain_choices();
        }
        if let Some((dep, cached)) = search.local_uncertain_calls.get(&call_node) {
            search.min_back = search.min_back.min(*dep);
            return cached.clone();
        }
        if let Some(cached) = self
            .read_constants
            .fn_cache
            .get_enclosing_choices(call_node)
        {
            return cached;
        }
        let depth = search.depth;
        search.depth += 1;
        let saved_back = search.min_back;
        search.min_back = usize::MAX;
        search.active_calls.insert(call_node, depth);
        let choices = self.compute_call_enclosing_choices(call_node, search);
        search.active_calls.remove(&call_node);
        search.depth = depth;
        let sub_back = search.min_back;
        if sub_back >= depth {
            search.min_back = saved_back;
            search.prune_popped(depth);
            self.read_constants
                .fn_cache
                .insert_enclosing_choices(call_node, choices.clone());
        } else if !choices.is_uncertain() {
            search.min_back = saved_back;
            search.clear_local();
            self.read_constants
                .fn_cache
                .insert_enclosing_choices(call_node, choices.clone());
        } else {
            search.min_back = saved_back.min(sub_back);
            search.prune_popped(depth);
            search
                .local_uncertain_calls
                .insert(call_node, (sub_back, choices.clone()));
        }
        choices
    }

    fn compute_call_enclosing_choices(
        &self,
        call_node: NodeId,
        search: &mut BoundarySearch<'ast>,
    ) -> Choices<'ast> {
        let nodes = self.bindings.semantic.nodes();
        let mut child_span = nodes.kind(call_node).span();
        let (mut seen_expr_stmt, mut uncertain) = (false, false);
        let mut found = Vec::new();
        let mut outer = None;
        let mut parents = nodes.ancestor_ids(call_node);
        while let Some(parent_id) = parents.next() {
            self.read_constants
                .fn_cache
                .record_call_guard_ancestor_step();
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
                        Some(self.enclosing_describe_after_fn(parent_id, &mut parents, search))
                    }
                    AstKind::FunctionBody(_) => {
                        Some(self.enclosing_describe_call(&mut parents, search))
                    }
                    _ => None,
                };
                if let Some(b) = b {
                    match b {
                        FnBoundary::Continue(span) => child_span = span,
                        FnBoundary::Jump(next) => {
                            outer = Some(self.call_enclosing_choices_inner(next, search));
                            break;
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
            if let Some(span) =
                self.apply_stmt_guard(parent, child_span, &mut found, &mut uncertain)
            {
                child_span = span;
            } else if let Some(span) = passthrough_stmt_span(parent, child_span) {
                child_span = span;
            } else if matches!(parent, AstKind::ForOfStatement(s) if s.body.span() == child_span && is_empty_array(&s.right))
            {
                return impossible_choices();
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
                match self.enclosing_describe_call(&mut parents, search) {
                    FnBoundary::Continue(span) => (seen_expr_stmt, child_span) = (false, span),
                    FnBoundary::Jump(next) => {
                        outer = Some(self.call_enclosing_choices_inner(next, search));
                        break;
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
        let mut choices = outer.unwrap_or_default();
        found.into_iter().rev().for_each(|c| choices.push(c));
        if uncertain {
            choices.mark_uncertain();
        }
        choices
    }
}
