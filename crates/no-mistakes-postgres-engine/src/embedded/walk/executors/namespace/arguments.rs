use super::{super::ScopeVisitor, EscapeKind};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, CallExpression, Expression};

const MEMBER_MUTATORS: &[(&str, &str)] = &[
    ("Object", "assign"),
    ("Object", "defineProperty"),
    ("Object", "defineProperties"),
    ("Object", "setPrototypeOf"),
    ("Reflect", "set"),
    ("Reflect", "defineProperty"),
    ("Reflect", "deleteProperty"),
    ("Reflect", "setPrototypeOf"),
];

impl ScopeVisitor<'_> {
    fn namespace_argument_escape(&self, callee: &Expression<'_>, index: usize) -> EscapeKind {
        if known_member_mutator(callee) {
            return if index == 0 {
                EscapeKind::MemberWrite
            } else {
                EscapeKind::Passed
            };
        }
        // `new Proxy(target, handler)` replaces the target even when `Proxy`
        // is an import. Other arguments keep the ordinary callee rule.
        match callee_name(callee) {
            Some("Proxy") if index == 0 => EscapeKind::MemberWrite,
            Some(name) if self.functions.declared_elsewhere(name) => EscapeKind::Passed,
            _ => EscapeKind::Exposed,
        }
    }

    pub(in crate::embedded::walk) fn is_trusted_inventory_call(
        &self,
        call: &CallExpression<'_>,
    ) -> bool {
        if known_member_mutator(&call.callee) {
            return false;
        }
        self.proven_executor(&call.callee)
            || self.proven_lock_helper(call).is_some()
            || crate::embedded::bindings::member_query_receiver(call)
                .is_some_and(|r| self.proven_executor(r) || self.namespace_expression(r))
            || self
                .resolve_inventory_callee(&call.callee)
                .is_some_and(|c| c.library(&self.inventory_helpers.library))
    }

    pub(in crate::embedded::walk) fn revoke_namespace_arguments(
        &mut self,
        callee: &Expression<'_>,
        arguments: &[Argument<'_>],
        deferred_transactions: &[usize],
    ) {
        self.revoke_args(callee, arguments, deferred_transactions, false, None, 0..0);
    }

    pub(in crate::embedded::walk) fn revoke_namespace_arguments_for_call(
        &mut self,
        call: &CallExpression<'_>,
        deferred_transactions: &[usize],
        invocations: std::ops::Range<usize>,
    ) {
        let skip_escape = self.executor_options.preserve_sql_receiver_identity
            && self.is_trusted_inventory_call(call);
        let span = (call.span.start, call.span.end);
        if !skip_escape
            && invocations.is_empty()
            && self.executor_options.preserve_sql_receiver_identity
        {
            self.record_guard_candidate(call);
        }
        let call_span = (self.executor_options.preserve_sql_receiver_identity
            && (self.inventory_helpers.guard_candidate(span).is_some()
                || !invocations.is_empty()
                || self.member_query_proof.opened_forwarded.contains_key(&span)))
        .then_some(span);
        self.revoke_args(
            &call.callee,
            &call.arguments,
            deferred_transactions,
            skip_escape,
            call_span,
            invocations,
        );
    }

    fn revoke_args(
        &mut self,
        callee: &Expression<'_>,
        arguments: &[Argument<'_>],
        deferred_transactions: &[usize],
        skip_escape: bool,
        call_span: Option<(u32, u32)>,
        invocations: std::ops::Range<usize>,
    ) {
        // An exact Function.bind receiver is copied, not handed to an opaque helper.
        if self.valid_query_bind(callee, arguments) {
            return;
        }
        for (index, argument) in arguments.iter().enumerate() {
            let expression = match argument {
                Argument::SpreadElement(spread) => Some(&spread.argument),
                _ => argument.as_expression(),
            };
            if let Some(expression) = expression {
                let span = oxc_span::GetSpan::span(expression);
                if self.executor_options.preserve_sql_receiver_identity
                    && self
                        .inventory_helpers
                        .value_uses
                        .contains(&(span.start, span.end))
                {
                    continue;
                }
                let recorded = !skip_escape
                    && !matches!(argument, Argument::SpreadElement(_))
                    && (self.inventory_helper_invocations[invocations.clone()]
                        .iter()
                        .any(|inv| inv.slot.as_ref().is_some_and(|s| s.arg_index() == index))
                        || call_span.is_some_and(|span| {
                            self.inventory_helpers.guard_candidate(span).is_some()
                                || self.all_opened_transaction_origins(expression, span.0)
                                    && self
                                        .member_query_proof
                                        .opened_forwarded
                                        .get(&span)
                                        .is_some_and(|slots| {
                                            slots.iter().any(|s| s.arg_index() == index)
                                        })
                        }));
                self.revoke_expression(
                    callee,
                    index,
                    expression,
                    deferred_transactions.contains(&index),
                    skip_escape,
                    recorded.then_some(call_span).flatten(),
                );
            }
        }
    }

    pub(in crate::embedded::walk) fn revoke_namespace_expression(
        &mut self,
        callee: &Expression<'_>,
        index: usize,
        expression: &Expression<'_>,
        defer_transaction: bool,
    ) {
        self.revoke_expression(callee, index, expression, defer_transaction, false, None);
    }

    fn revoke_expression(
        &mut self,
        callee: &Expression<'_>,
        index: usize,
        expression: &Expression<'_>,
        defer_transaction: bool,
        skip_escape: bool,
        call_span: Option<(u32, u32)>,
    ) {
        if self.executor_options.track_transaction_helpers && !defer_transaction {
            self.mutate_transaction_receiver(expression);
        }
        if !skip_escape {
            let kind = self.namespace_argument_escape(callee, index);
            let span = (kind != EscapeKind::MemberWrite)
                .then_some(call_span)
                .flatten();
            self.revoke_receiver_at(expression, kind, span);
        }
    }
}

fn callee_name<'a>(callee: &'a Expression<'a>) -> Option<&'a str> {
    match unwrap_ts_wrappers(callee) {
        Expression::Identifier(name) => Some(name.name.as_str()),
        _ => None,
    }
}

pub(super) fn known_member_mutator(callee: &Expression<'_>) -> bool {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(callee) else {
        return false;
    };
    let Expression::Identifier(object) = unwrap_ts_wrappers(&member.object) else {
        return false;
    };
    MEMBER_MUTATORS.iter().any(|(owner, property)| {
        object.name.as_str() == *owner && member.property.name.as_str() == *property
    })
}
