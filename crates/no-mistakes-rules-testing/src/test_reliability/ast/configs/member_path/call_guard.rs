use super::super::super::Collector;
use super::super::choices::{Choice, Choices};
use super::guard::{expr_guard, if_guard};
use super::is_transparent_wrapper;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrayExpressionElement, Expression};
use oxc_ast::AstKind;
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

enum ExprStep<'ast> {
    Stmt(Span),
    Guard(Choice<'ast>, Span),
    Pass(Span),
    Uncertain,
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
    fn enclosing_describe_after_fn(
        &self,
        parents: &mut impl Iterator<Item = AstKind<'ast>>,
    ) -> Option<Span> {
        for parent in parents {
            if is_transparent_wrapper(parent) {
                continue;
            }
            return match parent {
                AstKind::CallExpression(call) => (self.bindings.call(&call.callee).is_some()
                    || self.is_test_call(call))
                .then_some(call.span),
                _ => None,
            };
        }
        None
    }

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
        self.enclosing_describe_after_fn(parents)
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
                match parent {
                    AstKind::ArrowFunctionExpression(a) if a.is_expression() => {
                        let Some(span) = self.enclosing_describe_after_fn(&mut parents) else {
                            break;
                        };
                        child_span = span;
                        continue;
                    }
                    AstKind::FunctionBody(_) => {
                        let Some(span) = self.enclosing_describe_call(&mut parents) else {
                            break;
                        };
                        child_span = span;
                        continue;
                    }
                    _ => {}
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
