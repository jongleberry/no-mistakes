use super::ScopeVisitor;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn enter_function(&mut self, start: u32, executes_now: bool) {
        let proof = &mut self.member_query_proof;
        proof.next_function_id += 1;
        if executes_now || self.scoped.transaction_callback_starts.contains(&start) {
            let parent = proof.function_ids.last().copied().unwrap_or(0);
            proof
                .transaction_callbacks
                .parents
                .insert(proof.next_function_id, parent);
        }
        proof.function_ids.push(proof.next_function_id);
        self.var_scopes.push(self.scopes.len().saturating_sub(1));
        self.function_scopes
            .push(self.scopes.len().saturating_sub(1));
    }

    pub(in crate::embedded::walk) fn leave_function(&mut self) {
        self.member_query_proof.function_ids.pop();
        self.function_scopes.pop();
        self.var_scopes.pop();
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
