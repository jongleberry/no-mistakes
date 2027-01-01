#[derive(Clone)]
struct ConstructedReceivers {
    bindings: Vec<(usize, String)>,
    exclusive: bool,
    exported: bool,
    open_children: Vec<String>,
}

// An extends transition is synthetic and cannot itself prove instantiation.
// Only a non-exported abstract class with one private leaf can be narrowed.
fn constructed_receivers(
    file: &TsFileFacts,
    bindings: &ScopedNameMap<CallableId>,
    classes: &FxHashMap<CallableId, String>,
    aliases: &ScopedNameMap<IndexedAlias>,
) -> FxHashMap<CallableId, ConstructedReceivers> {
    if classes.is_empty() {
        return fx_map();
    }
    let mut children: FxHashMap<_, Vec<_>> = fx_map();
    let mut parents = fx_map();
    let mut constructed = fx_map();
    let exported = exported_receiver_classes(file, bindings, classes, aliases);
    let mut open = exported.clone();
    if open.is_empty() && file.abstract_classes.is_empty() {
        return fx_map();
    }
    for call in file.raw_function_calls() {
        if call.invocation != InvocationKind::Construct {
            continue;
        }
        let Some(scope) = call.callee_binding_scope else {
            continue;
        };
        let Some(&id) = scoped_name(bindings, scope, &call.callee) else {
            continue;
        };
        if let Some((child, _)) = class_base_owner(call) {
            parents.insert(child, id);
            children.entry(id).or_default().push(child);
        } else if !call.is_callback {
            constructed.insert(id, (scope, call.callee.as_str()));
        }
    }
    // Exporting a descendant also exposes inherited methods on its bases.
    // A private subclass or a runtime reference alone proves no such escape.
    let mut pending: Vec<_> = open.iter().copied().collect();
    while let Some(child) = pending.pop() {
        if let Some(parent) = parents.get(&child).copied().filter(|id| open.insert(*id)) {
            pending.push(parent);
        }
    }
    // A named class expression can have a display name different from its
    // module binding (notably a parenthesized default export).
    let mut open_children: FxHashMap<_, Vec<_>> = fx_map();
    for (scope, name, id) in &file.callable_bindings {
        if *scope == 0 && open.contains(id) {
            if let Some(&parent) = parents.get(id) {
                open_children.entry(parent).or_default().push(name.clone());
            }
        }
    }
    // A named extends clause records the heritage reference on the child
    // and the identifier in the enclosing scope. Any additional use may
    // expose the base to an alias, a mixin or an anonymous subclass.
    let mut references = fx_map();
    let mut erased = file.erased_references.iter().copied().peekable();
    for (index, usage) in file.symbol_references().iter().enumerate() {
        if erased.next_if_eq(&index).is_some() {
            continue;
        }
        if let Some(id) = usage.callee_binding_scope
            .and_then(|scope| scoped_name(bindings, scope, &usage.callee))
            .filter(|id| children.contains_key(*id))
        {
            *references.entry(*id).or_insert(0usize) += 1;
        }
    }
    // Concrete bases can be instantiated directly. Only abstract bases
    // can be narrowed to an exclusive child.
    let abstract_bases: FxHashSet<_> = file.abstract_classes.iter().copied().collect();
    abstract_bases.union(&open)
        .filter_map(|base| {
            let direct = children.get(base).map_or(&[][..], Vec::as_slice);
            let has_unknown = open.contains(base);
            let exclusive = matches!(direct, [child]
                if !has_unknown && references.get(base) == Some(&2) && !children.contains_key(child));
            let bindings = direct
                .iter()
                .filter_map(|id| constructed.get(id))
                .map(|&(scope, name)| (scope, name.to_owned()))
                .collect::<Vec<_>>();
            (has_unknown || !bindings.is_empty()).then_some((
                *base,
                ConstructedReceivers {
                    bindings,
                    exclusive,
                    exported: exported.contains(base),
                    open_children: open_children.remove(base).unwrap_or_default(),
                },
            ))
        })
        .collect()
}

impl CallableFileIndex {
    fn inherited_receiver(
        &self,
        owner: &ClassBindingTarget,
        caller: &str,
        member: &str,
    ) -> Option<&ClassBindingTarget> {
        let child = self.exclusive_child(owner)?;
        if self.private_instance_method(owner, member)
            || !self.can_enter_base_method(owner, child, caller)
        {
            return None;
        }
        if self.has_instance_accessor(child, member) {
            return Some(child);
        }
        self.instance_member_id(child, member).map(|_| child)
    }

    // An open hierarchy keeps its lexical edge as well as known constructed
    // overrides. Retain one physical call site for effect and initializer proofs.
    fn add_receiver_targets(
        &self,
        site: &mut ResolvedCallSite,
        edges: &mut Vec<Edge>,
        interner: &PathInterner,
    ) {
        if site.caller_id.is_some_and(|id| self.iteration_receivers.contains_key(&id)) {
            return;
        }
        let Some(member) = site.source_callee.strip_prefix("this.") else {
            return;
        };
        let ResolvedCallTarget::RepositoryFunction { file, scope } = &site.target else {
            return;
        };
        let Some((owner, false, caller)) =
            self.enclosing_this_class(site.caller.as_deref(), site.caller_id)
        else {
            return;
        };
        let Some(receivers) = owner.receiver.as_deref().filter(|r| !r.exclusive) else {
            return;
        };
        if self.private_instance_method(owner, member) {
            return;
        }
        let mut known = Vec::new();
        let mut has_unknown = self.open_receiver_enters(owner, caller);
        for (binding, name) in &receivers.bindings {
            let Some(child) = scoped_name(&self.class_bindings, *binding, name) else {
                continue;
            };
            if !self.can_enter_base_method(owner, child, caller) {
                continue;
            }
            let target = if self.has_instance_accessor(child, member) {
                has_unknown = true;
                self.instance_getter_id(child, member)
            } else {
                self.instance_member_id(child, member)
            };
            let Some(id) = target else {
                continue;
            };
            let scope = format!("{}/{}", child.scope, member);
            let node = NodeId::callable_in(interner, file, scope.clone(), id);
            edges.push((site.source_node(interner), node.clone(), EdgeKind::Call));
            known.push(ResolvedCallCandidate {
                target: KnownCallTarget::RepositoryFunction {
                    file: Arc::clone(file),
                    scope: interner.intern_str(scope),
                },
                node: Some(node),
            });
        }
        if has_unknown || !known.is_empty() {
            known.push(ResolvedCallCandidate {
                target: KnownCallTarget::RepositoryFunction {
                    file: Arc::clone(file),
                    scope: Arc::clone(scope),
                },
                node: site.target_node.take().map(|n| *n),
            });
            site.target = ResolvedCallTarget::Alternatives(
                ResolvedCallAlternatives::new(known, has_unknown).into(),
            );
        }
    }
}

include!("receiver_entry.rs");
include!("receiver_exports.rs");
include!("receiver_getters.rs");
