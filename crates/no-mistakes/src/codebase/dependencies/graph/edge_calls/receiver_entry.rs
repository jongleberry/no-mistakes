impl CallableFileIndex {
    // Visibility belongs to the declared member. A private caller can still
    // dispatch through an overridable public or protected method.
    fn private_instance_method(&self, owner: &ClassBindingTarget, member: &str) -> bool {
        !self.private_instance_methods.is_empty()
            && self.instance_member_id(owner, member)
                .is_some_and(|id| self.private_instance_methods.contains(&id))
    }

    fn can_enter_base_method(
        &self,
        owner: &ClassBindingTarget,
        child: &ClassBindingTarget,
        caller: &str,
    ) -> bool {
        // Constructors are chained through super(), not overridden methods.
        caller == "constructor"
            || self.private_instance_method(owner, caller)
            || self.instance_member_id(child, caller).is_none()
            || self.super_delegations.get(&child.class_id)
                .is_some_and(|methods| methods.contains(caller))
    }

    // Any instance method on the receiver can enter a base method via super.
    // Use class identity so a sibling or a static method cannot lend evidence.
    fn index_super_delegations(&mut self, file: &TsFileFacts) {
        if !self.has_receiver_targets() {
            return;
        }
        for call in &file.function_calls {
            let Some(method) = call.callee.strip_prefix("super.") else {
                continue;
            };
            let Some((class, false, _)) =
                self.enclosing_this_class(call.caller.as_deref(), call.caller_id)
            else {
                continue;
            };
            if call.invocation == InvocationKind::Call {
                let id = class.class_id;
                self.super_delegations.entry(id).or_default().insert(method.to_owned());
            }
        }
    }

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
                (!is_static && !self.can_enter_base_method(owner, child, method)).then_some(*id)
            })
            .collect()
    }
    fn index_super_delegations(&mut self, file: &TsFileFacts) {
        if file.abstract_classes.is_empty() {
            return;
        }
        // Reads and assignments can enter a base accessor without a call.
        let dispatch = &file.receiver_dispatch;
        let calls = file.function_calls.iter().map(|call| (call, None));
        let references = dispatch
            .super_access
            .iter()
            .map(|(&index, &access)| (&file.symbol_references[index], Some(access)));
        for (call, access) in calls.chain(references) {
            let Some(method) = call.callee.strip_prefix("super.") else {
                continue;
            };
            let Some((class, false, _)) =
                self.enclosing_this_class(call.caller.as_deref(), call.caller_id)
            else {
                continue;
            };
            // Taking a method value alone does not enter the base loop.
            if let Some((read, write)) = access {
                let Some(base) = class
                    .local_base
                    .as_deref()
                    .and_then(|name| self.unique_class_binding_named(name))
                else {
                    continue;
                };
                let getter = read
                    && dispatch
                        .getters
                        .get(&base.class_id)
                        .is_some_and(|members| members.contains(method));
                let setter = write
                    && dispatch
                        .setters
                        .get(&base.class_id)
                        .is_some_and(|members| members.contains(method));
                if !getter && !setter {
                    continue;
                }
            }
            if call.invocation == InvocationKind::Call {
                let id = class.class_id;
                self.super_delegations
                    .entry(id)
                    .or_default()
                    .insert(method.to_owned());
            }
        }
    }
}
