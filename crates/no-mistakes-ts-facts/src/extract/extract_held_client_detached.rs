use crate::extract::extract_held_client_awaited_calls::{
    collect_awaited_calls, promise_chain_receiver, promise_combinator,
};
use crate::fx::FxHashSet;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionExpression, CallExpression, ChainElement, Class, Expression, Function,
    IdentifierReference, Statement, UnaryExpression, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::operator::UnaryOperator;
use oxc_syntax::scope::ScopeFlags;

/// Only a direct immutable binding with no possible consumer proves detachment.
/// Include references in closures and treat shadowed names as ambiguous.
#[derive(Default)]
pub(super) struct Uses<'a> {
    candidates: Vec<(&'a str, (u32, u32))>,
    references: FxHashSet<&'a str>,
}

impl<'a> Uses<'a> {
    pub(super) fn candidate(&mut self, item: &VariableDeclarator<'a>, promise_is_global: bool) {
        if let (Some(id), Some(Expression::CallExpression(call))) =
            (item.id.get_binding_identifier(), item.init.as_ref())
        {
            let mut calls = FxHashSet::default();
            if let Some(receiver) = promise_chain_receiver(call) {
                collect_awaited_calls(receiver, promise_is_global, &mut calls);
            }
            calls.insert((call.span.start, call.span.end));
            let name = id.name.as_str();
            self.candidates
                .extend(calls.into_iter().map(|call| (name, call)));
        }
    }

    pub(super) fn collect(
        mut self,
        statements: &[Statement<'a>],
        detached: &mut FxHashSet<(u32, u32)>,
    ) {
        if self.candidates.is_empty() {
            return;
        }
        for stmt in statements {
            self.visit_statement(stmt);
        }
        if !self.references.contains("eval") {
            for (name, call) in self.candidates {
                if !self.references.contains(name) {
                    detached.insert(call);
                }
            }
        }
    }
}

impl<'a> Visit<'a> for Uses<'a> {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        self.references.insert(id.name.as_str());
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        // Discarding catch's result cannot join the request. Its arguments
        // can still capture or forward the original promise.
        if let (UnaryOperator::Void, Expression::CallExpression(call)) =
            (expr.operator, &expr.argument)
        {
            if matches!(&call.callee, Expression::StaticMemberExpression(member)
                if member.property.name == "catch" && matches!(member.object, Expression::Identifier(_)))
            {
                self.visit_arguments(&call.arguments);
                return;
            }
        }
        walk::walk_unary_expression(self, expr);
    }
}

/// Calls nested inside a returned expression (object/array literal, ordinary
/// call arguments, non-final sequence operands, or conditional tests) are not
/// awaited by a caller awaiting the function unless wrapped in `await`.
pub(in crate::extract) fn mark_unawaited_in_returned(
    expr: &Expression<'_>,
    promise_is_global: bool,
    detached: &mut FxHashSet<(u32, u32)>,
) {
    let mut visitor = ReturnedCalls {
        promise_is_global,
        detached,
    };
    visitor.walk_expr(expr, true);
}

struct ReturnedCalls<'b> {
    promise_is_global: bool,
    detached: &'b mut FxHashSet<(u32, u32)>,
}

impl ReturnedCalls<'_> {
    fn walk_call(&mut self, call: &CallExpression<'_>, awaited: bool) {
        if !awaited {
            self.detached.insert((call.span.start, call.span.end));
        }
        if awaited && self.promise_is_global && promise_combinator(call) {
            for (idx, arg) in call.arguments.iter().enumerate() {
                if let Some(arg_expr) = arg.as_expression() {
                    if idx == 0 {
                        match unwrap_ts_wrappers(arg_expr) {
                            Expression::ArrayExpression(arr) => {
                                for el in &arr.elements {
                                    if let Some(el_expr) = el.as_expression() {
                                        self.walk_expr(el_expr, true);
                                    } else if let oxc_ast::ast::ArrayExpressionElement::SpreadElement(
                                        spread,
                                    ) = el
                                    {
                                        self.walk_expr(&spread.argument, false);
                                    }
                                }
                            }
                            Expression::CallExpression(inner) => self.walk_call(inner, true),
                            _ => self.walk_expr(arg_expr, false),
                        }
                    } else {
                        self.walk_expr(arg_expr, false);
                    }
                }
            }
            return;
        }
        if let Some(receiver) = promise_chain_receiver(call).filter(|_| awaited) {
            self.walk_expr(receiver, true);
            self.visit_arguments(&call.arguments);
            return;
        }
        self.walk_expr(&call.callee, false);
        self.visit_arguments(&call.arguments);
    }

    fn walk_expr(&mut self, expr: &Expression<'_>, awaited: bool) {
        match unwrap_ts_wrappers(expr) {
            Expression::AwaitExpression(wait) => self.walk_expr(&wait.argument, true),
            Expression::ConditionalExpression(cond) => {
                self.walk_expr(&cond.test, false);
                self.walk_expr(&cond.consequent, awaited);
                self.walk_expr(&cond.alternate, awaited);
            }
            Expression::LogicalExpression(logic) => {
                self.walk_expr(&logic.left, awaited);
                self.walk_expr(&logic.right, awaited);
            }
            Expression::SequenceExpression(seq) => {
                if let Some((last, init)) = seq.expressions.split_last() {
                    for item in init {
                        self.walk_expr(item, false);
                    }
                    self.walk_expr(last, awaited);
                }
            }
            Expression::AssignmentExpression(assign) => {
                self.visit_assignment_target(&assign.left);
                self.walk_expr(&assign.right, awaited);
            }
            Expression::CallExpression(call) => self.walk_call(call, awaited),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::CallExpression(call) => self.walk_call(call, awaited),
                _ => walk::walk_chain_expression(self, chain),
            },
            other => walk::walk_expression(self, other),
        }
    }
}

impl<'a> Visit<'a> for ReturnedCalls<'_> {
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
    fn visit_class(&mut self, _: &Class<'a>) {}
    fn visit_expression(&mut self, expr: &Expression<'a>) {
        self.walk_expr(expr, false);
    }
}
