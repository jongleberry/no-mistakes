use super::{Parameter, ScopeVisitor};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;
use std::ops::Range;

type ProjectedCall = (usize, Vec<Parameter>, Option<(usize, String)>);

#[derive(Default)]
pub(in crate::embedded::walk) struct ProjectedBinds {
    pub(super) confirmed: Vec<ProjectedCall>,
    pub(super) pending: Vec<ProjectedCall>,
}

pub(in crate::embedded::walk) struct Capture {
    first_argument: u32,
    values: Vec<Option<String>>,
    receiver_values: Vec<Option<String>>,
}

impl<'a> ScopeVisitor<'a> {
    pub(in crate::embedded::walk) fn walk_with_lock_helper_arguments(
        &mut self,
        call: &CallExpression<'a>,
        binds: ProjectedBinds,
        imported: Range<usize>,
    ) {
        // An immediate function executes only after its arguments. Keep its
        // marker out of nested calls while evaluating those arguments.
        if let Some(start) = self
            .member_query_proof
            .immediate
            .take()
            .filter(|start| *start == unwrap_ts_wrappers(&call.callee).span().start)
        {
            self.visit_arguments(&call.arguments);
            self.member_query_proof.immediate = Some(start);
            self.visit_expression(&call.callee);
            return;
        }
        if binds.confirmed.is_empty() && binds.pending.is_empty() && imported.is_empty() {
            walk::walk_call_expression(self, call);
            return;
        }
        let Some(first) = call.arguments.first() else {
            walk::walk_call_expression(self, call);
            return;
        };
        let outer = self.helper_argument_capture.replace(Capture {
            first_argument: first.span().start,
            values: Vec::new(),
            receiver_values: Vec::new(),
        });
        walk::walk_call_expression(self, call);
        let captured = std::mem::replace(&mut self.helper_argument_capture, outer);
        let (values, receiver_values) = captured.map_or_else(
            || (Vec::new(), Vec::new()),
            |capture| (capture.values, capture.receiver_values),
        );
        for (index, parameters, receiver) in binds.confirmed {
            let call = &mut self.calls[index];
            if receiver_changed(receiver, &receiver_values) {
                call.forget_transaction();
            }
            call.bound_parameters = resolve(parameters, &values);
        }
        for (index, parameters, receiver) in binds.pending {
            let call = &mut self.pending_calls[index].call;
            if receiver_changed(receiver, &receiver_values) {
                call.forget_transaction();
            }
            call.bound_parameters = resolve(parameters, &values);
        }
        for invocation in &mut self.imported_lock_helpers[imported] {
            if receiver_changed(invocation.receiver.clone(), &receiver_values) {
                invocation.call.forget_transaction();
            }
            invocation.arguments.clone_from(&values);
        }
    }

    pub(in crate::embedded::walk) fn capture_lock_helper_arguments(
        &mut self,
        arguments: &[Argument<'a>],
    ) -> bool {
        if !self
            .helper_argument_capture
            .as_ref()
            .is_some_and(|capture| {
                arguments
                    .first()
                    .is_some_and(|argument| argument.span().start == capture.first_argument)
            })
        {
            return false;
        }
        let mut values = Vec::with_capacity(arguments.len());
        let mut receiver_values = Vec::with_capacity(arguments.len());
        for argument in arguments {
            values.push(
                argument
                    .as_expression()
                    .and_then(|expression| super::super::transaction::identity(self, expression)),
            );
            receiver_values.push(
                argument
                    .as_expression()
                    .and_then(|expression| receiver_identity(self, expression)),
            );
            self.visit_argument(argument);
        }
        if let Some(capture) = &mut self.helper_argument_capture {
            capture.values = values;
            capture.receiver_values = receiver_values;
        }
        true
    }
}

fn resolve(parameters: Vec<Parameter>, values: &[Option<String>]) -> Vec<Option<String>> {
    parameters
        .into_iter()
        .map(|parameter| match parameter {
            Parameter::Argument(index) => values.get(index).cloned().flatten(),
            Parameter::Literal(value) => Some(value),
            Parameter::Unknown => None,
        })
        .collect()
}

fn receiver_changed(receiver: Option<(usize, String)>, values: &[Option<String>]) -> bool {
    receiver.is_some_and(|(index, initial)| {
        values.get(index).and_then(Option::as_deref) != Some(initial.as_str())
    })
}

pub(super) fn receiver_identity(
    visitor: &ScopeVisitor<'_>,
    expression: &Expression<'_>,
) -> Option<String> {
    let receiver = match unwrap_ts_wrappers(expression) {
        Expression::StaticMemberExpression(member) if member.property.name == "query" => {
            &member.object
        }
        Expression::ObjectExpression(_) => expression,
        expression => expression,
    };
    super::super::transaction::identity(visitor, receiver)
}
