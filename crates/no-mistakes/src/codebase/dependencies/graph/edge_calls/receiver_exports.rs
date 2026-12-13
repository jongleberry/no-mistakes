// Follow immutable module aliases as well as exported declarations and
// renamed exports. Only a class from this file can own its receiver sites.
fn exported_receiver_classes(
    file: &TsFileFacts,
    bindings: &ScopedNameMap<CallableId>,
    classes: &FxHashMap<CallableId, String>,
    aliases: &ScopedNameMap<IndexedAlias>,
) -> FxHashSet<CallableId> {
    let mut visited = fx_set();
    let mut open: FxHashSet<_> = file.namespaces.members.iter()
        .filter(|member| member.exported && !file.private_constructor_classes.contains(&member.id))
        .map(|member| member.id)
        .collect();
    for export in file
        .exported_bindings
        .iter()
        .filter(|binding| binding.specifier.is_none())
    {
        let mut name = export.local.as_str();
        while visited.insert(name) {
            if let Some(&id) = scoped_name(bindings, 0, name) {
                if classes.contains_key(&id) && !file.private_constructor_classes.contains(&id) {
                    open.insert(id);
                    break;
                }
            }
            let Some(alias) = scoped_name(aliases, 0, name).filter(|a| a.invalidated_at.is_none())
            else {
                break;
            };
            name = &alias.target;
        }
    }
    open
}

impl CallableFileIndex {
    fn has_receiver_targets(&self) -> bool {
        self.class_bindings
            .values()
            .any(|scope| scope.values().any(|class| class.receiver.is_some()))
    }

    // A descendant exposes only the methods it can inherit or delegate to.
    // Follow each branch separately so a sibling cannot restore a hidden path.
    fn open_receiver_enters(&self, owner: &ClassBindingTarget, caller: &str) -> bool {
        let Some(root) = owner.receiver.as_deref() else {
            return false;
        };
        if root.exported || root.open_children.is_empty() {
            return root.exported;
        }
        let mut pending = vec![(owner, caller)];
        let mut visited = fx_set();
        while let Some((base, entry)) = pending.pop() {
            if !visited.insert((base.class_id, entry)) {
                continue;
            }
            let Some(receivers) = base.receiver.as_deref() else {
                continue;
            };
            if receivers.exported {
                return true;
            }
            for name in &receivers.open_children {
                let Some(child) = scoped_name(&self.class_bindings, 0, name) else {
                    return true;
                };
                if self.inherits_base_method(base, child, entry) {
                    pending.push((child, entry));
                }
                // Each delegate can be inherited or replaced independently
                // of the original method on the next descendant.
                if let Some(delegates) = self.delegates_for(child, entry) {
                    pending.extend(delegates.iter().map(|name| (child, name.as_str())));
                }
            }
        }
        false
    }
}
