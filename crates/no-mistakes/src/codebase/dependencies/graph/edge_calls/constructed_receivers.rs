#[derive(Clone)]
struct ConstructedReceivers {
    bindings: Vec<(usize, String)>,
    exclusive: bool,
    has_unknown: bool,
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
    let mut open = exported_receiver_classes(file, bindings, classes, aliases);
    if open.is_empty() && file.abstract_classes.is_empty() {
        return fx_map();
    }
    for call in &file.function_calls {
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
    // A named extends clause records the heritage reference on the child
    // and the identifier in the enclosing scope. Any additional use may
    // expose the base to an alias, a mixin or an anonymous subclass.
    let mut references = fx_map();
    let mut erased = file.erased_references.iter().copied().peekable();
    for (index, usage) in file.symbol_references.iter().enumerate() {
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
                    has_unknown,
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
        self.instance_member_id(child, member).map(|_| child)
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

    // An open hierarchy keeps its lexical edge as well as known constructed
    // overrides. Retain one physical call site for effect and initializer proofs.
    fn add_receiver_targets(
        &self,
        site: &mut ResolvedCallSite,
        edges: &mut Vec<Edge>,
        interner: &PathInterner,
    ) {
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
        for (binding, name) in &receivers.bindings {
            let Some(child) = scoped_name(&self.class_bindings, *binding, name) else {
                continue;
            };
            if !self.can_enter_base_method(owner, child, caller) {
                continue;
            }
            let Some(id) = self.instance_member_id(child, member) else {
                continue;
            };
            let scope = format!("{}/{}", child.scope, member);
            let node = NodeId::callable_in(interner, file, scope.clone(), id);
            edges.push((site.source_node(interner), node.clone(), EdgeKind::Call));
            known.push(ResolvedCallCandidate {
                target: KnownCallTarget::RepositoryFunction {
                    file: file.clone(),
                    scope,
                },
                node: Some(node),
            });
        }
        if receivers.has_unknown || !known.is_empty() {
            known.push(ResolvedCallCandidate {
                target: KnownCallTarget::RepositoryFunction {
                    file: file.clone(),
                    scope: scope.clone(),
                },
                node: site.target_node.take(),
            });
            site.target = ResolvedCallTarget::Alternatives(
                ResolvedCallAlternatives::new(known, receivers.has_unknown).into(),
            );
        }
    }
}

include!("receiver_entry.rs");
include!("receiver_exports.rs");
