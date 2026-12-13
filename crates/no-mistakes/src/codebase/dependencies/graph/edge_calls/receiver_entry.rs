impl CallableFileIndex {
    fn exclusive_child(&self, owner: &ClassBindingTarget) -> Option<&ClassBindingTarget> {
        let receivers = owner.receiver.as_deref().filter(|r| r.exclusive)?;
        let (scope, name) = receivers.bindings.first()?;
        scoped_name(&self.class_bindings, *scope, name)
    }

    // Retain lexical graph edges for structural queries. A per-item search
    // must not start inside a method the only receiver has replaced.
    fn replaced_callers(&self, file: &TsFileFacts) -> FxHashSet<CallableId> {
        file.callable_scope_ids
            .iter()
            .filter_map(|(id, scope)| {
                let (owner, is_static, method) =
                    self.enclosing_this_class(Some(scope), Some(*id))?;
                let child = self.exclusive_child(owner)?;
                (!is_static && !self.can_enter_base_method(child, method)).then_some(*id)
            })
            .collect()
    }
}
