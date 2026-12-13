#[derive(Clone)]
struct ConstructedReceivers {
    bindings: Vec<(usize, String)>,
    exclusive: bool,
}

// An extends transition is synthetic and cannot itself prove instantiation.
// Only a non-exported abstract class with one private leaf can be narrowed.
fn constructed_receivers(
    file: &TsFileFacts,
    bindings: &ScopedNameMap<CallableId>,
) -> FxHashMap<CallableId, ConstructedReceivers> {
    if file.abstract_classes.is_empty() {
        return fx_map();
    }
    let mut children: FxHashMap<_, Vec<_>> = fx_map();
    let mut constructed = fx_map();
    // Exports name module bindings, including aliases never used with new.
    let open: FxHashSet<_> = file
        .exported_bindings
        .iter()
        .filter(|binding| binding.specifier.is_none())
        .filter_map(|binding| scoped_name(bindings, 0, &binding.local).copied())
        .chain(file.namespaces.members.iter().filter(|m| m.exported).map(|m| m.id))
        .collect();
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
            children.entry(id).or_default().push(child);
        } else if !call.is_callback {
            constructed.insert(id, (scope, call.callee.as_str()));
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
    file.abstract_classes
        .iter()
        .filter_map(|base| {
            let direct = children.get(base)?;
            let exclusive = matches!(direct.as_slice(), [child]
            if references.get(base) == Some(&2)
                && !open.contains(base) && !open.contains(child) && !children.contains_key(child));
            let bindings = direct
                .iter()
                .filter_map(|id| constructed.get(id))
                .map(|&(scope, name)| (scope, name.to_owned()))
                .collect::<Vec<_>>();
            (!bindings.is_empty()).then_some((
                *base,
                ConstructedReceivers {
                    bindings,
                    exclusive,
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
        if !self.can_enter_base_method(child, caller) {
            return None;
        }
        self.instance_member_id(child, member).map(|_| child)
    }

    // Any instance method on the receiver can enter a base method via super.
    // Use class identity so a sibling or a static method cannot lend evidence.
    fn index_super_delegations(&mut self, file: &TsFileFacts) {
        if file.abstract_classes.is_empty() {
            return;
        }
        // Reads and assignments can enter a base accessor without a call.
        let calls = file.function_calls.iter().map(|call| (call, false));
        let references = file.symbol_references.iter().map(|call| (call, true));
        for (call, reference) in calls.chain(references) {
            let Some(method) = call.callee.strip_prefix("super.") else {
                continue;
            };
            let Some((class, false, _)) =
                self.enclosing_this_class(call.caller.as_deref(), call.caller_id)
            else {
                continue;
            };
            // Taking a method value alone does not enter the base loop.
            if reference && !class.local_base.as_deref()
                .and_then(|name| self.unique_class_binding_named(name))
                .and_then(|base| file.receiver_dispatch.accessors.get(&base.class_id))
                .is_some_and(|members| members.contains(method))
            {
                continue;
            }
            if call.invocation == InvocationKind::Call {
                let id = class.class_id;
                self.super_delegations.entry(id).or_default().insert(method.to_owned());
            }
        }
    }

    fn can_enter_base_method(&self, child: &ClassBindingTarget, caller: &str) -> bool {
        // Constructors are chained through super(), not overridden methods.
        caller == "constructor" || self.instance_member_id(child, caller).is_none()
            || self.super_delegations.get(&child.class_id)
                .is_some_and(|methods| methods.contains(caller))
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
        let mut known = Vec::new();
        for (binding, name) in &receivers.bindings {
            let Some(child) = scoped_name(&self.class_bindings, *binding, name) else {
                continue;
            };
            if !self.can_enter_base_method(child, caller) {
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
        if !known.is_empty() {
            known.push(ResolvedCallCandidate {
                target: KnownCallTarget::RepositoryFunction {
                    file: file.clone(),
                    scope: scope.clone(),
                },
                node: site.target_node.take(),
            });
            site.target = ResolvedCallTarget::Alternatives(
                ResolvedCallAlternatives::new(known, false).into(),
            );
        }
    }
}

include!("receiver_entry.rs");
