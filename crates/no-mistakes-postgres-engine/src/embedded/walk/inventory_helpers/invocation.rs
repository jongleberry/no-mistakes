use super::super::ScopeVisitor;
use super::model::{ExecutorSlot, HelperCallee, InventoryHelperInvocation};
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlKind};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{CallExpression, Expression, ObjectPropertyKind};

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn record_inventory_helper_call(
        &mut self,
        call: &CallExpression<'_>,
    ) {
        if self.proven_executor(&call.callee) {
            return;
        }
        let callee = self.resolve_inventory_callee(&call.callee);
        let callee_name = inventory_callee_name(&call.callee);
        let mut saw_spread = false;
        for (index, argument) in call.arguments.iter().enumerate() {
            let Some(expression) = argument.as_expression() else {
                saw_spread = true;
                continue;
            };
            if let Some(fact) =
                self.transaction_argument_fact(call, expression, &callee_name, index)
            {
                let slot =
                    (!saw_spread && !call.optional).then_some(ExecutorSlot::Positional(index));
                self.push_inventory_invocation(call, callee.clone(), slot, fact);
                continue;
            }
            if let Expression::ObjectExpression(obj) = unwrap_ts_wrappers(expression) {
                for prop in &obj.properties {
                    match prop {
                        ObjectPropertyKind::ObjectProperty(prop) => {
                            let Some(fact) = self.transaction_argument_fact(
                                call,
                                &prop.value,
                                &callee_name,
                                index,
                            ) else {
                                continue;
                            };
                            let static_key = prop
                                .key
                                .static_name()
                                .filter(|_| !prop.key.is_computed())
                                .and_then(|name| name.as_str().map(str::to_owned));
                            let slot = (!saw_spread && !call.optional)
                                .then_some(static_key)
                                .flatten()
                                .map(|key| ExecutorSlot::OptionProperty(index, key));
                            self.push_inventory_invocation(call, callee.clone(), slot, fact);
                        }
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            if let Some(fact) = self.transaction_argument_fact(
                                call,
                                &spread.argument,
                                &callee_name,
                                index,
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
    ) -> Option<EmbeddedSqlCall> {
        self.lock_helper_access(expression)?;
        let receiver = self.lock_helper_receiver(expression);
        let mut fact = EmbeddedSqlCall::default();
        super::super::transaction::annotate_receiver(self, receiver, call.span.start, &mut fact);
        super::super::transaction::annotate_pending_receiver(self, receiver, &mut fact);
        if !fact.executor_transaction_known || fact.transaction_id.is_none() {
            return None;
        }
        fact.lock_scope_analysis = true;
        fact.callback_transport = arg_index == 0
            && call.arguments.len() == 2
            && matches!(unwrap_ts_wrappers(&call.callee), Expression::Identifier(id) if self.scoped.factories.contains(id.name.as_str()) && self.binding(id.name.as_str()).is_none())
            && matches!(
                call.arguments[1].as_expression().map(unwrap_ts_wrappers),
                Some(Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_))
            );
        super::super::transaction::annotate_execution_location(
            self,
            call,
            &mut fact,
            super::super::transaction::execution_scope(self),
        );
        fact.execution_loop = self.execution_loop;
        fact.line = byte_offset_to_line(self.source, call.span.start as usize);
        fact.callee = callee_name.to_owned();
        fact.kind = EmbeddedSqlKind::Dynamic;
        Some(fact)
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
            });
    }

    fn resolve_inventory_callee(&self, callee: &Expression<'_>) -> Option<HelperCallee> {
        match unwrap_ts_wrappers(callee) {
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                if let Some(binding) = self.binding(name) {
                    let scoped_start = binding
                        .inventory_fn_start
                        .or_else(|| binding.value_identity.map(|id| id.get() - 1));
                    if let Some(start) = scoped_start {
                        if self.inventory_helpers.scoped.contains_key(&start) {
                            return Some(HelperCallee::LocalFn(start));
                        }
                    }
                    // Top-level const/function bindings live in scope 0.
                    let in_top_scope = self
                        .scopes
                        .iter()
                        .enumerate()
                        .rev()
                        .find(|(_, scope)| scope.contains_key(name))
                        .is_some_and(|(index, _)| index == 0);
                    if !in_top_scope {
                        return None;
                    }
                }
                Some(HelperCallee::Name(name.to_owned()))
            }
            Expression::StaticMemberExpression(member) if !member.optional => {
                let Expression::Identifier(ns) = unwrap_ts_wrappers(&member.object) else {
                    return None;
                };
                if self.binding(ns.name.as_str()).is_some()
                    || !self.constant_namespaces.contains(ns.name.as_str())
                {
                    return None;
                }
                Some(HelperCallee::Member(
                    ns.name.to_string(),
                    member.property.name.to_string(),
                ))
            }
            _ => None,
        }
    }
}

fn inventory_callee_name(callee: &Expression<'_>) -> String {
    match unwrap_ts_wrappers(callee) {
        Expression::Identifier(id) => id.name.to_string(),
        Expression::StaticMemberExpression(member) => {
            format!(
                "{}.{}",
                inventory_callee_name(&member.object),
                member.property.name
            )
        }
        _ => "<call>".to_owned(),
    }
}
