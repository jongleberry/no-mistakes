impl CallableFileIndex {
    fn resolve_this_member(
        &self,
        caller: Option<&str>,
        caller_id: Option<crate::codebase::dependencies::extract::CallableId>,
        callee: &str,
        invocation: InvocationKind,
    ) -> Option<ResolvedLocalCallee> {
        if invocation != InvocationKind::Call {
            return None;
        }
        let (receiver, member) = callee.split_once('.')?;
        if !matches!(receiver, "this" | "super") {
            return None;
        }
        if member.is_empty() || member.contains('.') {
            return None;
        }
        if let Some(bound) = caller_id.and_then(|id| self.iteration_receivers.get(&id)) {
            let (scope, name) = bound.binding.as_ref()?;
            let class = scoped_name(&self.class_bindings, *scope, name)?;
            return self.resolve_this_member_on_class(class, member, !bound.instance);
        }
        let (class, caller_is_static, method) = self.enclosing_this_class(caller, caller_id)?;
        if receiver == "this" && !caller_is_static && self.initialized_field(class, member) {
            return None;
        }
        let start = if receiver == "super" {
            self.unique_class_binding_named(class.local_base.as_deref()?)?
        } else if !caller_is_static {
            self.inherited_receiver(class, method, member).unwrap_or(class)
        } else {
            class
        };
        self.resolve_this_member_on_class(start, member, caller_is_static)
    }

    fn enclosing_this_class<'a>(
        &self,
        caller: Option<&'a str>,
        caller_id: Option<crate::codebase::dependencies::extract::CallableId>,
    ) -> Option<(&ClassBindingTarget, bool, &'a str)> {
        let mut scope = caller?;
        loop {
            let (parent, method) = scope.rsplit_once('/')?;
            if self.class_scopes.contains(parent) {
                let class = self.unique_class_binding(parent)?;
                let caller_is_static =
                    self.this_caller_is_static(class, method, caller_id, caller != Some(scope))?;
                return Some((class, caller_is_static, method));
            }
            scope = parent;
        }
    }

    fn this_caller_is_static(
        &self,
        class: &ClassBindingTarget,
        caller_method: &str,
        caller_id: Option<crate::codebase::dependencies::extract::CallableId>,
        nested: bool,
    ) -> Option<bool> {
        let static_ids = [
            class.static_member_ids.get(caller_method),
            class.static_getter_ids.get(caller_method),
            class.static_setter_ids.get(caller_method),
        ];
        let is_static = |id: CallableId| static_ids.contains(&Some(&id));
        let display = format!("{}/{}", class.scope, caller_method);
        let ids = self.scope_ids_by_display.get(&display);
        if let Some(caller_id) = caller_id {
            if is_static(caller_id) {
                return Some(true);
            }
            // A lexical callback has its own identity. Within one class,
            // namesake method bodies are disjoint and their parser IDs mark
            // their starts, so the last start before the callback owns it.
            if nested && static_ids.iter().any(Option::is_some) {
                let owner = ids?.iter().copied().filter(|id| *id < caller_id).max()?;
                return Some(is_static(owner));
            }
            if ids.is_some_and(|ids| ids.contains(&caller_id)) {
                return Some(false);
            }
        }
        let ids = ids?;
        (ids.len() == 1).then_some(is_static(ids[0]))
    }

    fn unique_class_binding(&self, display: &str) -> Option<&ClassBindingTarget> {
        let mut found: Option<&ClassBindingTarget> = None;
        for target in self
            .class_bindings
            .values()
            .flat_map(|bindings| bindings.values())
        {
            if target.scope != display {
                continue;
            }
            if found.is_some_and(|existing| existing.class_id != target.class_id) {
                return None;
            }
            found = Some(target);
        }
        found
    }

    fn unique_class_binding_named(&self, name: &str) -> Option<&ClassBindingTarget> {
        let mut found: Option<&ClassBindingTarget> = None;
        for bindings in self.class_bindings.values() {
            let Some(target) = bindings.get(name) else {
                continue;
            };
            if found.is_some_and(|existing| existing.class_id != target.class_id) {
                return None;
            }
            found = Some(target);
        }
        found
    }

    fn resolve_this_member_on_class<'a>(
        &'a self,
        mut class: &'a ClassBindingTarget,
        member: &str,
        caller_is_static: bool,
    ) -> Option<ResolvedLocalCallee> {
        let mut visited = fx_set();
        loop {
            if !visited.insert(class.class_id) {
                return None;
            }
            if let Some(resolved) = self.this_member_on_own_class(class, member, caller_is_static) {
                return resolved;
            }
            let base = class.local_base.as_deref()?;
            class = self.unique_class_binding_named(base)?;
        }
    }

    fn this_member_on_own_class(
        &self,
        class: &ClassBindingTarget,
        member: &str,
        caller_is_static: bool,
    ) -> Option<Option<ResolvedLocalCallee>> {
        if caller_is_static {
            if let Some(id) = class.static_member_ids.get(member) {
                return Some(Some(self.this_member_callee(class, member, *id)));
            }
            return (class.static_getter_ids.contains_key(member)
                || class.static_setter_ids.contains_key(member)
                || self.instance_member_id(class, member).is_some())
                .then_some(None);
        }
        // Keep the read edge even when the subsequent invocation is unknown.
        // A setter alone still shadows the inherited property.
        if self.has_instance_accessor(class, member) {
            return Some(self.instance_getter_id(class, member)
                .map(|id| self.this_member_callee(class, member, id)));
        }
        if let Some(id) = self.instance_member_id(class, member) {
            return Some(Some(self.this_member_callee(class, member, id)));
        }
        class.static_member_ids.contains_key(member).then_some(None)
    }

    fn this_member_callee(
        &self,
        class: &ClassBindingTarget,
        member: &str,
        callable_id: crate::codebase::dependencies::extract::CallableId,
    ) -> ResolvedLocalCallee {
        ResolvedLocalCallee {
            callee: format!("{}/{}", class.scope, member),
            callable_id: Some(callable_id),
        }
    }

    fn instance_member_id(
        &self,
        class: &ClassBindingTarget,
        member: &str,
    ) -> Option<crate::codebase::dependencies::extract::CallableId> {
        let display = format!("{}/{}", class.scope, member);
        let ids = self.scope_ids_by_display.get(&display)?;
        let static_id = class.static_member_ids.get(member);
        let mut found = None;
        for id in ids {
            if self.instance_members.get(id).is_some_and(|(owner, _)| *owner != class.class_id)
                || static_id == Some(id)
                || class.static_getter_ids.get(member) == Some(id)
                || class.static_setter_ids.get(member) == Some(id)
            {
                continue;
            }
            if found.is_some() {
                return None;
            }
            found = Some(*id);
        }
        found
    }
}
