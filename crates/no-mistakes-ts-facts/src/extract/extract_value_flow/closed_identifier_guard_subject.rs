use super::{
    reference, Expression, FiniteIdentifierGuard, GuardCall, GuardKind, GuardPlace, GuardSubject,
    ImportCollector, ValueExpression,
};

impl ImportCollector {
    pub fn record_finite_guard_call(
        &mut self,
        call: &oxc_ast::ast::CallExpression<'_>,
        index: usize,
    ) {
        let subject = reference::some_subject(call)
            .map(|(name, offset)| ValueExpression::Named {
                scope: self.callee_binding_scope(&name),
                name,
                offset,
                context: self.current_function_id(),
            })
            .or_else(|| {
                let target = reference::collection(call)
                    .and_then(|_| call.arguments.first())
                    .and_then(|arg| arg.as_expression())
                    .and_then(reference::coalesce_target)?;
                Some(self.value_expression(target))
            });
        let collection_scope = match call.callee.get_inner_expression() {
            Expression::StaticMemberExpression(member) => {
                reference::identifier_name(&member.object)
                    .and_then(|name| self.callee_binding_scope(&name))
            }
            _ => None,
        };
        self.finite_guard_calls.insert(
            call.span.start,
            GuardCall {
                index,
                subject,
                collection_scope,
            },
        );
    }

    /// `call` is the start of the checking call.
    pub(super) fn push_call_guard(
        &mut self,
        call: u32,
        argument: usize,
        place: GuardPlace,
        kind: GuardKind,
    ) {
        let GuardPlace {
            context,
            from,
            skipped,
            ..
        } = place;
        let Some(captured) = self.finite_guard_calls.get(&call) else {
            return;
        };
        let value = if matches!(kind, GuardKind::ClosedSet { .. }) {
            captured.subject.as_ref()
        } else {
            None
        }
        .or_else(|| {
            self.value_flow
                .calls
                .get(captured.index)?
                .arguments
                .get(argument)
        });
        let Some(value) = value else { return };
        let Some((name, scope, members)) = reference::value(value) else {
            return;
        };
        let mut until = place.until;
        if self.collect_identifier_provenance {
            let mut writes = self.value_flow.identifier_writes.iter().filter(|write| {
                write.scope == scope
                    && write.name == name
                    && reference::write_overlaps(&write.members, &members)
            });
            if writes.clone().any(|write| {
                write.context == context
                    && write.at >= call
                    && write.at < from
                    && !(skipped.0 < write.at && write.at <= skipped.1)
            }) {
                return;
            }
            if writes.any(|write| write.context != context) {
                if !matches!(kind, GuardKind::ClosedSet { .. }) {
                    return;
                }
                until = self.undisturbed_until(&place);
                if until <= from {
                    return;
                }
            }
        }
        let subject = self.guard_subject(&name, scope, from, &members);
        if subject.is_none() {
            let guard = self.value_flow.finite_identifier_guards.len();
            self.unresolved_guard_scopes.push((guard, scope));
        }
        self.value_flow
            .finite_identifier_guards
            .push(FiniteIdentifierGuard {
                context,
                name,
                members,
                from,
                until,
                kind,
                subject,
            });
    }

    fn guard_subject(
        &self,
        name: &str,
        scope: usize,
        at: u32,
        members: &[String],
    ) -> Option<GuardSubject> {
        if let Some(binding) = self.value_flow.bindings.iter().rev().find(|binding| {
            binding.scope == scope
                && binding.name == name
                && binding.declared_at <= at
                && binding.invalidated_at.is_none_or(|end| at < end)
        }) {
            if !members.is_empty() && matches!(binding.value, ValueExpression::Unknown) {
                return None;
            }
            return Some(GuardSubject::Binding {
                scope,
                declared_at: binding.declared_at,
            });
        }
        self.value_flow.parameters.iter().find_map(|parameter| {
            // A destructured parameter is checked by its own name, as any other.
            (parameter.scope == scope && parameter.name == name).then_some(
                GuardSubject::Parameter {
                    scope,
                    owner: parameter.owner,
                    index: parameter.index,
                },
            )
        })
    }
}
