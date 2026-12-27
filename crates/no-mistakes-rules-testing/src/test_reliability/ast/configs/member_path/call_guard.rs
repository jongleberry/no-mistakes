use super::super::super::Collector;
use super::super::choices::{Choice, Choices};
use super::guard::{expr_guard, has_prior_exit, passthrough_stmt_span, stmt_guard};
use super::is_transparent_wrapper;
use oxc_ast::AstKind;
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

enum ExprStep<'ast> {
    Stmt(Span),
    Guard(Choice<'ast>, Span),
    Pass(Span),
    Uncertain,
}

enum FnBoundary {
    Continue(Span),
    Uncertain,
    Stop,
}

fn step_expr(parent: AstKind<'_>, child: Span) -> ExprStep<'_> {
    if let Some(choice) = expr_guard(parent, child) {
        return ExprStep::Guard(choice, parent.span());
    }
    match parent {
        AstKind::ExpressionStatement(_)
        | AstKind::ReturnStatement(_)
        | AstKind::ThrowStatement(_)
        | AstKind::VariableDeclaration(_)
        | AstKind::ExportDefaultDeclaration(_) => ExprStep::Stmt(parent.span()),
        AstKind::IfStatement(s) if s.test.span() == child => ExprStep::Stmt(s.span),
        AstKind::WhileStatement(s) if s.test.span() == child => ExprStep::Stmt(s.span),
        AstKind::DoWhileStatement(s) if s.test.span() == child => ExprStep::Stmt(s.span),
        AstKind::ForOfStatement(s) if s.right.span() == child => ExprStep::Stmt(s.span),
        AstKind::ForInStatement(s) if s.right.span() == child => ExprStep::Stmt(s.span),
        AstKind::SwitchStatement(s) if s.discriminant.span() == child => ExprStep::Stmt(s.span),
        AstKind::UnaryExpression(_)
        | AstKind::AwaitExpression(_)
        | AstKind::SequenceExpression(_)
        | AstKind::BinaryExpression(_)
        | AstKind::VariableDeclarator(_)
        | AstKind::ArrayExpression(_)
        | AstKind::ObjectProperty(_)
        | AstKind::ObjectExpression(_)
        | AstKind::SpreadElement(_)
        | AstKind::TemplateLiteral(_)
        | AstKind::TaggedTemplateExpression(_)
        | AstKind::NewExpression(_) => ExprStep::Pass(parent.span()),
        AstKind::CallExpression(c) if !c.optional => ExprStep::Pass(c.span),
        AstKind::StaticMemberExpression(m) if !m.optional => ExprStep::Pass(m.span),
        AstKind::ComputedMemberExpression(m) if !m.optional => ExprStep::Pass(m.span),
        AstKind::LogicalExpression(l) if l.left.span() == child => ExprStep::Pass(l.span),
        AstKind::ConditionalExpression(c) if c.test.span() == child => ExprStep::Pass(c.span),
        AstKind::AssignmentExpression(a) if !a.operator.is_logical() => ExprStep::Pass(a.span),
        _ => ExprStep::Uncertain,
    }
}

impl<'ast> Collector<'_, 'ast> {
    fn enclosing_describe_after_fn(
        &self,
        fn_span: Span,
        parents: &mut impl Iterator<Item = AstKind<'ast>>,
    ) -> FnBoundary {
        let mut span = fn_span;
        for parent in parents {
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
                    } else if call.optional && call.callee.span() == span {
                        FnBoundary::Uncertain
                    } else {
                        FnBoundary::Stop
                    }
                }
                _ => FnBoundary::Stop,
            };
        }
        FnBoundary::Stop
    }

    fn enclosing_describe_call(
        &self,
        parents: &mut impl Iterator<Item = AstKind<'ast>>,
    ) -> FnBoundary {
        match parents.next() {
            Some(fn_kind @ (AstKind::ArrowFunctionExpression(_) | AstKind::Function(_))) => {
                self.enclosing_describe_after_fn(fn_kind.span(), parents)
            }
            _ => FnBoundary::Stop,
        }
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
            if !seen_expr_stmt && matches!(parent, AstKind::ChainExpression(_)) {
                uncertain = true;
                break;
            }
            if is_transparent_wrapper(parent) {
                child_span = parent.span();
                continue;
            }
            if !seen_expr_stmt {
                let boundary = match parent {
                    AstKind::ArrowFunctionExpression(a) if a.is_expression() => {
                        Some(self.enclosing_describe_after_fn(a.span, &mut parents))
                    }
                    AstKind::FunctionBody(_) => Some(self.enclosing_describe_call(&mut parents)),
                    _ => None,
                };
                if let Some(b) = boundary {
                    match b {
                        FnBoundary::Continue(span) => child_span = span,
                        FnBoundary::Uncertain => {
                            uncertain = true;
                            break;
                        }
                        FnBoundary::Stop => break,
                    }
                    continue;
                }
                match step_expr(parent, child_span) {
                    ExprStep::Stmt(span) => (seen_expr_stmt, child_span) = (true, span),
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
                match self.enclosing_describe_call(&mut parents) {
                    FnBoundary::Continue(span) => (seen_expr_stmt, child_span) = (false, span),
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
