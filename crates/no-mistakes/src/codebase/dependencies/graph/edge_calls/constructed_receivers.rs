#[derive(Clone)]
struct ConstructedReceivers {
    bindings: Vec<(usize, String)>,
    exclusive: bool,
    delegates: Arc<FxHashSet<(CallableId, String)>>,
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
    let exported: FxHashSet<_> = file
        .exported_bindings
        .iter()
        .filter(|binding| binding.specifier.is_none())
        .map(|binding| binding.local.as_str())
        .collect();
    let mut open = fx_set();
    let mut delegates = fx_set();
    for call in &file.function_calls {
        if let (InvocationKind::Call, Some(owner), Some(method)) = (
            call.invocation,
            call.caller_id,
            call.callee.strip_prefix("super."),
        ) {
            delegates.insert((owner, method.to_owned()));
        }
        if call.invocation != InvocationKind::Construct {
            continue;
        }
        let Some(scope) = call.callee_binding_scope else {
            continue;
        };
        let Some(&id) = scoped_name(bindings, scope, &call.callee) else {
            continue;
        };
        if exported.contains(call.callee.as_str()) {
            open.insert(id);
        }
        if let Some((child, _)) = class_base_owner(call) {
            children.entry(id).or_default().push(child);
        } else if !call.is_callback {
            constructed.insert(id, (scope, call.callee.as_str()));
        }
    }
    let delegates = Arc::new(delegates);
    file.abstract_classes
        .iter()
        .filter_map(|base| {
            let direct = children.get(base)?;
            let exclusive = matches!(direct.as_slice(), [child]
            if !open.contains(base) && !open.contains(child) && !children.contains_key(child));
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
                    delegates: Arc::clone(&delegates),
                },
            ))
        })
        .collect()
}

impl CallableFileIndex {
    fn inherited_receiver(
        &self,
        owner: &ClassBindingTarget,
        member: &str,
    ) -> Option<&ClassBindingTarget> {
        let receivers = owner.receiver.as_deref().filter(|r| r.exclusive)?;
        let (scope, name) = receivers.bindings.first()?;
        let child = scoped_name(&self.class_bindings, *scope, name)?;
        // A super call preserves the receiver even if the caller was overridden.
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
        let Some(member) = site.source_callee.strip_prefix("this.") else {
            return;
        };
        let ResolvedCallTarget::RepositoryFunction { file, scope } = &site.target else {
            return;
        };
        let Some((owner, false)) =
            self.enclosing_this_class(site.caller.as_deref(), site.caller_id)
        else {
            return;
        };
        let Some(receivers) = owner.receiver.as_deref().filter(|r| !r.exclusive) else {
            return;
        };
        let Some((_, caller)) = site.caller.as_deref().and_then(|s| s.rsplit_once('/')) else {
            return;
        };
        let mut known = Vec::new();
        for (binding, name) in &receivers.bindings {
            let Some(child) = scoped_name(&self.class_bindings, *binding, name) else {
                continue;
            };
            // A replacement body cannot execute this loop unless it delegates.
            if self
                .instance_member_id(child, caller)
                .is_some_and(|id| !receivers.delegates.contains(&(id, caller.to_owned())))
            {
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
