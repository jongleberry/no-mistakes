use super::super::super::simple_callee_name;
use super::plain_call;
use super::{
    BranchGuard, FiniteIdentifierGuard, GuardCall, GuardKind, GuardSubject, ImportCollector,
    SetMethod, ValueExpression,
};
use crate::extract::CallableId;
use oxc_ast::ast::{Argument, Expression, Statement};
use oxc_span::GetSpan;

#[path = "closed_identifier_branch_guards.rs"]
mod branches;
#[path = "closed_identifier_guard_reference.rs"]
mod reference;
#[path = "closed_identifier_guard_subject.rs"]
mod subject;

impl ImportCollector {
    pub fn record_finite_identifier_guards(&mut self, statements: &[Statement<'_>], until: u32) {
        if !self.collect_value_flow {
            return;
        }
        // `until` is the end of the block that dominates later statements.
        self.record_identifier_guards(statements, until);
    }

    fn record_identifier_guards(&mut self, statements: &[Statement<'_>], until: u32) {
        for statement in statements {
            self.record_identifier_guard(statement, until);
        }
    }

    fn record_identifier_guard(&mut self, statement: &Statement<'_>, until: u32) {
        reference::closed_set_guards(statement, |call| {
            let Some((collection, method)) = reference::collection(call) else {
                return;
            };
            let Some(kind) = self.closed_set_kind(call.span.start, collection, method) else {
                return;
            };
            let context = self.current_function_id();
            self.push_call_guard(
                call.span.start,
                0,
                context,
                statement.span().end,
                until,
                kind,
            );
        });
        self.note_assertion_guard(statement, until);
        super::metadata::note_guard(self, statement, until);
        match statement {
            Statement::BlockStatement(block) => {
                self.record_identifier_guards(&block.body, block.span.end);
            }
            Statement::IfStatement(branch) => {
                self.record_identifier_guard(&branch.consequent, branch.consequent.span().end);
                if let Some(alternate) = &branch.alternate {
                    self.record_identifier_guard(alternate, alternate.span().end);
                }
            }
            _ => {}
        }
    }

    fn closed_set_kind(
        &self,
        call: u32,
        collection: String,
        method: SetMethod,
    ) -> Option<GuardKind> {
        Some(GuardKind::ClosedSet {
            collection,
            method,
            scope: self.finite_guard_calls.get(&call)?.collection_scope,
        })
    }

    fn note_assertion_guard(&mut self, statement: &Statement<'_>, until: u32) {
        match statement {
            Statement::ExpressionStatement(expression) => {
                if let Some(call) = plain_call(&expression.expression) {
                    self.note_assertion_call(call, statement.span().end, until);
                }
            }
            Statement::VariableDeclaration(declaration) => {
                for binding in &declaration.declarations {
                    if let Some(call) = binding.init.as_ref().and_then(|value| plain_call(value)) {
                        self.note_assertion_call(call, binding.span.end, until);
                    }
                }
            }
            _ => {}
        }
    }

    fn note_assertion_call(
        &mut self,
        call: &oxc_ast::ast::CallExpression<'_>,
        from: u32,
        until: u32,
    ) {
        if call
            .arguments
            .iter()
            .any(|argument| matches!(argument, Argument::SpreadElement(_)))
        {
            return;
        }
        let Some(callee) = simple_callee_name(&call.callee) else {
            return;
        };
        for argument in 0..call.arguments.len() {
            if call.arguments[argument]
                .as_expression()
                .and_then(reference::expression)
                .is_none()
            {
                continue;
            }
            let context = self.current_function_id();
            self.push_call_guard(
                call.span.start,
                argument,
                context,
                from,
                until,
                GuardKind::Assertion {
                    callee: callee.clone(),
                    argument,
                    call: call.span.start,
                },
            );
        }
    }
}
