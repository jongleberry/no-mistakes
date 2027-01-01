use super::{resolve, ScopeVisitor};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{CallExpression, Expression, ExpressionStatement};
use oxc_span::GetSpan;

mod chain;
pub(super) use chain::chain;

impl<'a> ScopeVisitor<'a> {
    /// Remembers a call whose return value is discarded as an expression statement.
    pub(super) fn note_statement_call(&mut self, statement: &ExpressionStatement<'a>) {
        self.note_discarded_call(&statement.expression);
    }

    fn note_discarded_call(&mut self, expression: &Expression<'a>) {
        match unwrap_ts_wrappers(expression) {
            Expression::CallExpression(call) => {
                self.statement_calls.insert(call.span.start);
            }
            Expression::AwaitExpression(awaited) => {
                self.note_discarded_call(&awaited.argument);
            }
            Expression::LogicalExpression(logical) => {
                self.note_discarded_call(&logical.right);
            }
            Expression::ConditionalExpression(branch) => {
                self.note_discarded_call(&branch.consequent);
                self.note_discarded_call(&branch.alternate);
            }
            Expression::SequenceExpression(sequence) => {
                for element in &sequence.expressions {
                    self.note_discarded_call(element);
                }
            }
            Expression::UnaryExpression(unary)
                if unary.operator == oxc_ast::ast::UnaryOperator::Void =>
            {
                self.note_discarded_call(&unary.argument);
            }
            _ => {}
        }
    }

    pub(super) fn visit_sql_call(&mut self, call: &CallExpression<'a>) {
        let callee_span = unwrap_ts_wrappers(&call.callee).span();
        self.executor_direct_refs
            .insert((callee_span.start, callee_span.end));
        self.note_invoked_executor(call);
        self.record_undeclared_executor_call(call);
        if self.head_calls_only {
            self.visit_head_call(call);
            return;
        }
        self.note_builder_append(call);
        self.note_call_fragment_append(call);
        // `helper(builder)` on an imported builder helper appends its fixed
        // fragments to `builder`, so it composes like `builder.append(...)`.
        let statement_append = super::imported::builder_statement(self, call);
        // `q.append(a).append(b)`: the outer call applies every link in order.
        let consumed = self.consumed_links.contains(&call.span.start);
        let links = if statement_append.is_some() || consumed {
            None
        } else {
            chain(call)
        };
        if let Some(chain) = &links {
            self.consume_inner_links(chain);
        }
        let helper_effect = if statement_append.is_some() {
            (Vec::new(), None)
        } else {
            self.call_builder_effect(call)
        };
        let given = self.given_calls(call, statement_append.as_ref().map(|(name, _)| name));
        let append_effect = match (&statement_append, &links) {
            (Some((name, _)), _) => self.hole_append_effect(name),
            (None, Some(chain)) => self.append_alias_effect(chain.links[0]),
            (None, None) if consumed => Vec::new(),
            (None, None) => self.append_alias_effect(call),
        };
        if self.suppress_nested_builder_fragments == 0 {
            if let Some(argument) = call.arguments.first() {
                let sql_text = resolve::appended_builder_fragment(call, self);
                if sql_text.is_some() || resolve::is_builder_append(call, self) {
                    self.push_fragment(
                        byte_offset_to_line(self.source, argument.span().start as usize),
                        sql_text,
                        argument.as_expression(),
                        Some(call.span.start),
                    );
                }
            }
        }
        let (variants, variants_limit) =
            crate::embedded::forms_limit::capture(|| match (&statement_append, &links) {
                (Some((name, hole)), _) => Some((
                    name.clone(),
                    self.appended_hole_variants(name, hole, call.span.start),
                )),
                (None, Some(chain)) => Some((chain.root.clone(), self.chain_variants(chain))),
                (None, None) if consumed => None,
                (None, None) => self.appended_variants(call),
            });
        match (&statement_append, &links) {
            (Some((name, hole)), _) => resolve::apply_hole_append(self, name, hole),
            (None, Some(chain)) => self.apply_chain(chain),
            (None, None) if consumed => {}
            (None, None) => resolve::apply_append(self, call),
        }
        if let Some((name, values)) = variants {
            self.set_variants(&name, values, variants_limit);
        }
        let first_call = self.calls.len();
        let first_pending = self.pending_calls.len();
        let first_helper = self.imported_lock_helpers.len();
        let first_inv = self.inventory_helper_invocations.len();
        let mut binds = super::lock_helpers::arguments::ProjectedBinds::default();
        let ended_transactions = self.record_lock_helper_call(call, &mut binds);
        let invs = first_inv..self.inventory_helper_invocations.len();
        let before = (self.calls.len(), self.pending_calls.len());
        if self.record_configured_call(call) {
            self.imported_lock_helpers.truncate(first_helper);
        }
        let helpers = first_helper..self.imported_lock_helpers.len();
        let span = (call.span.start, call.span.end);
        if before == (self.calls.len(), self.pending_calls.len())
            && self
                .inventory_helpers
                .opened_destructured_sql
                .contains(&span)
        {
            self.record_opened_destructured_sql(call);
        } else if before.0 == self.calls.len() && self.inventory_helpers.queries.contains_key(&span)
        {
            if let Some(argument) = crate::embedded::first_call_argument(call) {
                self.execution_output(call, argument);
            }
            let mut query = self.helper_query(call);
            query.execution_range = span;
            self.inventory_helpers.queries.insert(span, query);
        }
        let after = (self.calls.len(), self.pending_calls.len());
        let arguments = self.begin_executor_arguments(call, before);
        self.record_argument_append_effects(&append_effect, call.span.start);
        let invocation = self.begin_argument_invocation(call);
        let exemptions = self.begin_safe_builder_arguments(
            call,
            &helper_effect.0,
            statement_append.as_ref().map(|(name, _)| name.as_str()),
            &given,
        );
        super::transaction::note_method_boundary_read(self, call);
        let ended_before = self.transaction_options.helper_ended_transactions.len();
        let obj_guards = self.begin_call_objects(call, invs.clone());
        self.forget_iterated_callback_effects(call);
        self.walk_with_lock_helper_arguments(call, binds, helpers.clone());
        self.end_call_objects(obj_guards);
        self.builder_reference_exemptions.truncate(exemptions);
        self.finish_argument_invocation(invocation);
        self.record_argument_helper_effects(&helper_effect.0, call.span.start);
        if let Some(arguments) = arguments {
            // Capture all argument evaluations before this invocation consumes the builder.
            self.finish_executor_arguments(call, arguments);
        }
        self.invalidate_argument_receivers(
            first_call..after.0,
            first_pending..after.1,
            helpers.clone(),
            ended_before,
        );
        let direct_ended = super::transaction::end_boundary(self, call, before, after);
        let state = &mut self.transaction_options;
        state.mutated.extend(ended_transactions.iter().copied());
        state.helper_ended_transactions.extend(ended_transactions);
        state.helper_ended_transactions.extend(direct_ended);
        self.apply_call_builder_effect(helper_effect);
        self.apply_given_calls(given);
        self.apply_append_alias_effect(append_effect);
        // An unknown helper can replace a module namespace's `.query` export.
        if self.proven_lock_helper(call).is_none() {
            self.revoke_lock_helper_arguments(call, helpers, invs);
        }
    }
}
