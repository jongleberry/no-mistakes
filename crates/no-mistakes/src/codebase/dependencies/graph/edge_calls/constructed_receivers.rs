// Only narrow a local abstract class with a single direct, constructed leaf.
// An extends transition is synthetic and cannot itself prove instantiation.
fn constructed_receivers(
    file: &TsFileFacts,
    bindings: &ScopedNameMap<CallableId>,
) -> FxHashMap<CallableId, (usize, String)> {
    if file.abstract_classes.is_empty() {
        return fx_map();
    }
    let mut children = fx_map();
    let mut constructed = fx_map();
    let exported: FxHashSet<_> = file
        .exported_bindings
        .iter()
        .filter(|binding| binding.specifier.is_none())
        .map(|binding| binding.local.as_str())
        .collect();
    for call in &file.function_calls {
        if call.invocation != InvocationKind::Construct {
            continue;
        }
        let Some(scope) = call.callee_binding_scope else {
            continue;
        };
        let Some(id) = scoped_name(bindings, scope, &call.callee) else {
            continue;
        };
        if let Some((child, _)) = class_base_owner(call) {
            // Keep ancestry even for exported classes. A public intermediate
            // class cannot prove a closed hierarchy for its own parent.
            children
                .entry(*id)
                .and_modify(|only| *only = None)
                .or_insert_with(|| (!exported.contains(call.callee.as_str())).then_some(child));
        } else if !call.is_callback && !exported.contains(call.callee.as_str()) {
            constructed.insert(*id, (scope, call.callee.as_str()));
        }
    }
    file.abstract_classes
        .iter()
        .filter_map(|base| {
            let child = children.get(base).copied().flatten()?;
            let &(scope, name) = constructed.get(&child)?;
            (!children.contains_key(&child)).then(|| (*base, (scope, name.to_owned())))
        })
        .collect()
}

impl CallableFileIndex {
    fn inherited_receiver(
        &self,
        owner: &ClassBindingTarget,
        member: &str,
    ) -> Option<&ClassBindingTarget> {
        let (scope, name) = owner.receiver.as_deref()?;
        let child = scoped_name(&self.class_bindings, *scope, name)?;
        // A super call preserves the receiver even if the caller was overridden.
        // Only an instance override can replace the lexical target.
        self.instance_member_id(child, member).map(|_| child)
    }
}
