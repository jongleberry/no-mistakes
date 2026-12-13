fn index_initialized_fields(file: &TsFileFacts) -> FxHashMap<CallableId, FxHashSet<String>> {
    let mut fields: FxHashMap<_, FxHashSet<_>> = fx_map();
    for (owner, name) in &file.initialized_fields {
        fields.entry(*owner).or_default().insert(name.clone());
    }
    fields
}

impl CallableFileIndex {
    // Own properties precede the prototype chain. Start at the lexical
    // class because derived fields are installed only after super returns.
    fn initialized_field<'a>(&'a self, mut class: &'a ClassBindingTarget, member: &str) -> bool {
        if self.initialized_fields.is_empty() {
            return false;
        }
        let mut visited = fx_set();
        while visited.insert(class.class_id) {
            if self.initialized_fields.get(&class.class_id).is_some_and(|names| names.contains(member)) {
                return true;
            }
            let Some(base) = class.local_base.as_deref().and_then(|name| self.unique_class_binding_named(name)) else {
                break;
            };
            class = base;
        }
        false
    }

    fn instance_getter_id(&self, class: &ClassBindingTarget, member: &str) -> Option<CallableId> {
        let ids = self
            .scope_ids_by_display
            .get(&format!("{}/{}", class.scope, member))?;
        ids.iter()
            .copied()
            .find(|id| self.instance_members.get(id) == Some(&(class.class_id, InvocationKind::Get)))
    }

    fn is_getter_node(&self, node: Option<&NodeId>) -> bool {
        matches!(node, Some(NodeId::Symbol { callable_id: Some(id), .. })
            if matches!(self.instance_members.get(id), Some((_, InvocationKind::Get))))
    }

    // Evaluating the property executes the getter. The subsequent call can
    // invoke an unknown returned function or a known override on another receiver.
    fn split_getter_read(&self, site: &mut ResolvedCallSite) -> Option<ResolvedCallSite> {
        if self.instance_members.is_empty()
            || site.invocation != InvocationKind::Call
            || !(site.source_callee.starts_with("this.")
                || site.source_callee.starts_with("super."))
        {
            return None;
        }
        let mut read = match &site.target {
            ResolvedCallTarget::RepositoryFunction { .. }
                if self.is_getter_node(site.target_node.as_ref()) =>
            {
                let read = site.clone();
                site.target = ResolvedCallTarget::Unknown;
                site.target_node = None;
                read
            }
            ResolvedCallTarget::Alternatives(targets) => {
                let (getters, methods): (Vec<_>, Vec<_>) = targets
                    .known()
                    .iter()
                    .cloned()
                    .partition(|target| self.is_getter_node(target.node.as_ref()));
                if getters.is_empty() {
                    return None;
                }
                let mut read = site.clone();
                read.target = ResolvedCallTarget::Alternatives(
                    ResolvedCallAlternatives::new(getters, false).into(),
                );
                site.target = if methods.is_empty() {
                    ResolvedCallTarget::Unknown
                } else {
                    ResolvedCallTarget::Alternatives(
                        ResolvedCallAlternatives::new(methods, true).into(),
                    )
                };
                read
            }
            _ => return None,
        };
        read.invocation = InvocationKind::Get;
        Some(read)
    }
}
