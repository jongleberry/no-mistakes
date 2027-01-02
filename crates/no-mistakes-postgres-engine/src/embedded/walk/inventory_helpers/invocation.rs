use super::super::ScopeVisitor;
use super::{ExecutorSlot, HelperCallee, InventoryHelperInvocation};
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlKind};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{CallExpression, Expression, ObjectPropertyKind};
use oxc_span::GetSpan;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn record_inventory_helper_call(
        &mut self,
        call: &CallExpression<'_>,
    ) {
        if self.proven_executor(&call.callee) {
            return;
        }
        let callee = self
            .inventory_helpers
            .imports
            .get(&call.span.start)
            .cloned()
            .or_else(|| self.resolve_inventory_callee(&call.callee));
        let callee_name =
            &self.source[call.callee.span().start as usize..call.callee.span().end as usize];
        let span = (call.span.start, call.span.end);
        if let Some(name) = self.inventory_helpers.call_names.get_mut(&span) {
            callee_name.clone_into(name);
        }
        let allow_client = !callee
            .as_ref()
            .is_some_and(|c| c.library(&self.inventory_helpers.library))
            || matches!(
                unwrap_ts_wrappers(&call.callee),
                Expression::Identifier(id)
                    if matches!(self.inventory_helpers.library_statements.get(id.name.as_str()), Some(Some(_)))
            );
        let mut saw_spread = false;
        for (index, argument) in call.arguments.iter().enumerate() {
            let Some(expression) = argument.as_expression() else {
                saw_spread = true;
                continue;
            };
            let span = expression.span();
            if self
                .inventory_helpers
                .value_uses
                .contains(&(span.start, span.end))
            {
                continue;
            }
            if let Some(fact) =
                self.transaction_argument_fact(call, expression, callee_name, index, allow_client)
            {
                let slot =
                    (!saw_spread && !call.optional).then_some(ExecutorSlot::Positional(index));
                self.push_inventory_invocation(call, callee.clone(), slot, fact);
                continue;
            }
            if let Expression::Identifier(id) = super::unwrap_empty_object_fallback(expression) {
                let vars = super::super::transaction::options::option_vars(self, id);
                if !vars.is_empty() {
                    for (mut fact, prop) in vars {
                        self.finish_inventory_fact(call, callee_name, &mut fact);
                        let slot = (!saw_spread && !call.optional)
                            .then_some(ExecutorSlot::OptionProperty(index, prop));
                        self.push_inventory_invocation(call, callee.clone(), slot, fact);
                    }
                    continue;
                }
            }
            if let Expression::ObjectExpression(obj) = unwrap_ts_wrappers(expression) {
                for prop in &obj.properties {
                    match prop {
                        ObjectPropertyKind::ObjectProperty(prop) => {
                            let Some(fact) = self.transaction_argument_fact(
                                call,
                                &prop.value,
                                callee_name,
                                index,
                                allow_client,
                            ) else {
                                continue;
                            };
                            let slot = (!saw_spread && !call.optional && !prop.key.is_computed())
                                .then(|| prop.key.static_name())
                                .flatten()
                                .and_then(|name| name.as_str().map(str::to_owned))
                                .map(|key| ExecutorSlot::OptionProperty(index, key));
                            self.push_inventory_invocation(call, callee.clone(), slot, fact);
                        }
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            if let Some(fact) = self.transaction_argument_fact(
                                call,
                                &spread.argument,
                                callee_name,
                                index,
                                allow_client,
                            ) {
                                self.push_inventory_invocation(call, None, None, fact);
                            }
                        }
                        ObjectPropertyKind::MethodProperty(_) => {}
                    }
                }
            }
        }
    }

    fn transaction_argument_fact(
        &self,
        call: &CallExpression<'_>,
        expression: &Expression<'_>,
        callee_name: &str,
        arg_index: usize,
        allow_client: bool,
    ) -> Option<EmbeddedSqlCall> {
        let client_receiver = if allow_client {
            match unwrap_ts_wrappers(expression) {
                Expression::StaticMemberExpression(member)
                    if !member.optional
                        && member.property.name == "client"
                        && !super::super::transaction::options::callable(self, &member.object)
                        && self.lock_helper_access(&member.object).is_some() =>
                {
                    Some(self.lock_helper_receiver(&member.object))
                }
                _ => None,
            }
        } else {
            None
        };
        let receiver = match client_receiver {
            Some(receiver) => receiver,
            None => {
                self.lock_helper_access(expression)?;
                self.lock_helper_receiver(expression)
            }
        };
        let mut fact = EmbeddedSqlCall::default();
        super::super::transaction::annotate_receiver(self, receiver, call.span.start, &mut fact);
        super::super::transaction::annotate_pending_receiver(self, receiver, &mut fact);
        fact.transaction_id?;
        fact.callback_transport = arg_index == 0
            && call.arguments.len() == 2
            && matches!(unwrap_ts_wrappers(&call.callee), Expression::Identifier(id) if self.scoped.factories.contains(id.name.as_str()) && self.binding(id.name.as_str()).is_none())
            && matches!(
                call.arguments[1].as_expression().map(unwrap_ts_wrappers),
                Some(Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_))
            );
        self.finish_inventory_fact(call, callee_name, &mut fact);
        Some(fact)
    }

    fn finish_inventory_fact(
        &self,
        call: &CallExpression<'_>,
        callee_name: &str,
        fact: &mut EmbeddedSqlCall,
    ) {
        fact.lock_scope_analysis = true;
        super::super::transaction::annotate_execution_location(
            self,
            call,
            fact,
            super::super::transaction::execution_scope(self),
        );
        fact.execution_loop = self.execution_loop;
        fact.line = byte_offset_to_line(self.source, call.span.start as usize);
        fact.callee = callee_name.to_owned();
        fact.kind = EmbeddedSqlKind::Dynamic;
    }

    fn push_inventory_invocation(
        &mut self,
        call: &CallExpression<'_>,
        callee: Option<HelperCallee>,
        slot: Option<ExecutorSlot>,
        fact: EmbeddedSqlCall,
    ) {
        let relative_owners = self
            .provisional
            .iter()
            .find(|span| Some(span.start) == fact.transaction_id)
            .map_or_else(Vec::new, |span| span.owners.clone());
        self.inventory_helper_invocations
            .push(InventoryHelperInvocation {
                callee,
                slot,
                relative_owners,
                call: fact,
                span: (call.span.start, call.span.end),
                gap: None,
                sql: self.passed_sql(call),
            });
    }
}
