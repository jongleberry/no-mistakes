use super::{
    byte_offset_to_line, CallExpression, EmbeddedSqlCall, EmbeddedSqlKind, Invocation, ScopeVisitor,
};
impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn revoke_lock_helper_arguments(
        &mut self,
        call: &CallExpression<'_>,
        helpers: std::ops::Range<usize>,
        invocations: std::ops::Range<usize>,
    ) {
        let deferred = self.imported_lock_helpers[helpers]
            .iter()
            .filter(|invocation| invocation.deferred_receiver_escape())
            .map(|invocation| invocation.executor)
            .collect::<Vec<_>>();
        self.revoke_namespace_arguments_for_call(call, &deferred, invocations);
    }

    pub(super) fn record_unknown_lock_helper(&mut self, call: &CallExpression<'_>, name: &str) {
        for (executor, argument) in call.arguments.iter().enumerate() {
            let Some(expression) = argument.as_expression() else {
                continue;
            };
            let span = oxc_span::GetSpan::span(expression);
            if self
                .inventory_helpers
                .value_uses
                .contains(&(span.start, span.end))
                || self.lock_helper_access(expression).is_none()
            {
                continue;
            }
            let receiver = self.lock_helper_receiver(expression);
            let mut fact = EmbeddedSqlCall::default();
            super::super::transaction::annotate_receiver(
                self,
                receiver,
                call.span.start,
                &mut fact,
            );
            super::super::transaction::annotate_pending_receiver(self, receiver, &mut fact);
            if !fact.executor_transaction_known || fact.transaction_id.is_none() {
                continue;
            }
            fact.lock_scope_analysis = true;
            fact.lock_helper_origin = true;
            // Only the inventory excludes configured callback transport. Other
            // transaction checks still need the unknown receiver escape.
            fact.callback_transport = executor == 0
                && call.arguments.len() == 2
                && self.scoped.factories.contains(name)
                && self.binding(name).is_none()
                && matches!(
                    call.arguments[1]
                        .as_expression()
                        .map(super::unwrap_ts_wrappers),
                    Some(
                        super::Expression::ArrowFunctionExpression(_)
                            | super::Expression::FunctionExpression(_)
                    )
                );
            fact.track_share_lock_writes = self.executor_options.track_share_lock_writes;
            super::super::transaction::annotate_execution_location(
                self,
                call,
                &mut fact,
                super::super::transaction::execution_scope(self),
            );
            fact.execution_loop = self.execution_loop;
            fact.line = byte_offset_to_line(self.source, call.span.start as usize);
            fact.callee = name.to_owned();
            fact.kind = EmbeddedSqlKind::Dynamic;
            fact.execution_unconditional = self.helper_execution_unconditional();
            let relative_owners = self
                .provisional
                .iter()
                .find(|span| Some(span.start) == fact.transaction_id)
                .map_or_else(Vec::new, |span| span.owners.clone());
            self.imported_lock_helpers.push(Invocation {
                relative_owners,
                accesses: call
                    .arguments
                    .iter()
                    .map(|argument| {
                        argument
                            .as_expression()
                            .and_then(|value| self.lock_helper_access(value))
                    })
                    .collect(),
                resolve_helper: self.awaited_lock_helper_calls.contains(&call.span.start)
                    && !call.optional
                    && self.imported_names.contains(name)
                    && self.lookup(name).is_none()
                    && call
                        .arguments
                        .iter()
                        .all(|argument| argument.as_expression().is_some()),
                name: name.to_owned(),
                executor,
                receiver: super::arguments::receiver_identity(self, expression)
                    .map(|identity| (executor, identity)),
                arguments: Vec::new(),
                call: fact,
                span: (call.span.start, call.span.end),
            });
        }
    }
}

impl ScopeVisitor<'_> {
    pub(super) fn helper_execution_unconditional(&self) -> bool {
        use super::super::transaction::{execution_scope, execution_unconditional};
        execution_unconditional(self, execution_scope(self))
    }
}
