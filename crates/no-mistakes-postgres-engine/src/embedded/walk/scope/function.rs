use super::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn enter_function(&mut self, start: u32, executes_now: bool) {
        self.enter_outputs(
            start,
            executes_now || self.member_query_proof.immediate == Some(start),
        );
        self.blocks.enter();
        let proof = &mut self.member_query_proof;
        proof.next_function_id += 1;
        let callback = self.scoped.transaction_callback_starts.contains(&start);
        proof.callback_frames.push(callback);
        if executes_now || callback {
            let parent = proof.function_ids.last().copied().unwrap_or(0);
            proof
                .transaction_callbacks
                .parents
                .insert(proof.next_function_id, parent);
        }
        if proof.immediate == Some(start) {
            let parent = proof.function_ids.last().copied();
            let (owner, outer) = parent
                .and_then(|id| proof.immediate_owners.get(&id).copied())
                .unwrap_or((parent, None));
            proof.immediate_owners.insert(
                proof.next_function_id,
                (owner, outer.or(self.execution_loop)),
            );
        }
        proof.function_ids.push(proof.next_function_id);
        if let Some(&scope_id) = proof.scope_ids.last() {
            proof.scope_loop_depths.insert(scope_id, 0);
        }
        self.var_scopes.push(self.scopes.len().saturating_sub(1));
        self.function_scopes
            .push(self.scopes.len().saturating_sub(1));
    }

    pub(in crate::embedded::walk) fn leave_function(&mut self) {
        self.leave_outputs();
        self.blocks.leave();
        self.member_query_proof.function_ids.pop();
        self.member_query_proof.callback_frames.pop();
        self.function_scopes.pop();
        self.var_scopes.pop();
    }

    pub(in crate::embedded::walk) fn note_returned_callback_call(
        &mut self,
        expression: &Expression<'_>,
    ) {
        if self.executor_options.track_transaction_helpers
            && self.transaction_options.suspended == 0
            && self.member_query_proof.callback_frames.last() == Some(&true)
        {
            if let Expression::CallExpression(call) = unwrap_ts_wrappers(expression) {
                self.awaited_lock_helper_calls.insert(call.span.start);
            }
        }
    }

    pub(in crate::embedded::walk) fn record_opaque_callback(&mut self, start: u32) {
        if self.scoped.opaque_transaction_calls.contains(&start) {
            let scope = super::super::transaction::execution_scope(self);
            self.member_query_proof
                .transaction_callbacks
                .opaque_callers
                .insert(scope);
        }
    }

    /// True when `name` is an outer function's binding mutated from a nested
    /// function. Walking a nested declaration is not executing it, so those
    /// appends must not rewrite the outer SQL.
    pub(in crate::embedded::walk) fn append_crosses_function(&self, name: &str) -> bool {
        let Some(&fn_start) = self.function_scopes.last() else {
            return false;
        };
        self.scopes
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, scope)| scope.contains_key(name).then_some(index))
            .is_some_and(|index| index < fn_start)
    }
}

impl ScopeVisitor<'_> {
    // A synchronous literal callee runs in its caller's execution order.
    // Nested closures still get their own function identity.
    pub(in crate::embedded::walk) fn immediate_callee(
        &mut self,
        call: &oxc_ast::ast::CallExpression<'_>,
    ) {
        use oxc_ast::ast::BindingPattern;
        let (start, params) = match unwrap_ts_wrappers(&call.callee) {
            Expression::ArrowFunctionExpression(arrow) if !arrow.r#async => {
                (arrow.span.start, &arrow.params)
            }
            Expression::FunctionExpression(function)
                if !function.r#async && !function.generator =>
            {
                (function.span.start, &function.params)
            }
            _ => return,
        };
        self.member_query_proof.immediate = Some(start);
        for (param, argument) in params.items.iter().zip(&call.arguments) {
            // A spread ends positional correspondence.
            let Some(value) = argument.as_expression() else {
                break;
            };
            if let (BindingPattern::BindingIdentifier(id), Expression::ObjectExpression(_)) =
                (&param.pattern, unwrap_ts_wrappers(value))
            {
                self.member_query_proof
                    .fresh_parameters
                    .insert(id.span.start);
            }
        }
    }

    pub(in crate::embedded::walk) fn parameter_execution(
        &self,
        offset: u32,
    ) -> (Option<u32>, Option<u32>) {
        let proof = &self.member_query_proof;
        let function = proof.function_ids.last().copied();
        let (owner, outer) = function
            .and_then(|id| proof.immediate_owners.get(&id).copied())
            .unwrap_or((function, None));
        // Initializers and iterable expressions execute once per loop entry.
        // An enclosing loop can still repeat the entire inner statement.
        let repeated = outer.or(self.execution_loop).filter(|id| {
            !proof
                .loop_inputs
                .get(id)
                .is_some_and(|span| span.start <= offset && offset < span.end)
        });
        (owner, repeated)
    }
}
