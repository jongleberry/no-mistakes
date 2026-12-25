#[derive(Clone)]
struct ReachabilityTransition {
    callee: crate::codebase::dependencies::extract::CallableId,
    requires_constructed_caller: bool,
    constructs_callee: bool,
}

fn import_scopes(
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    roots: ImportRoots,
) -> HashSet<crate::codebase::dependencies::extract::CallableId> {
    if let Some(precomputed) = &facts.call_demand.import_reachability {
        return match roots {
            ImportRoots::Dependency => precomputed.dependency.clone(),
            ImportRoots::Evaluation => precomputed.evaluation.clone(),
            ImportRoots::Exported => precomputed.exported.clone(),
            ImportRoots::Resource => precomputed.resource.clone(),
        };
    }
    if !facts.has_function_calls() {
        return HashSet::new();
    }
    import_scopes_from_calls(facts, facts.function_calls(), roots)
}

fn import_scopes_from_calls(
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    calls: &[FunctionCall],
    roots: ImportRoots,
) -> HashSet<crate::codebase::dependencies::extract::CallableId> {
    use crate::codebase::dependencies::extract::InvocationKind;
    let known_scopes = known_function_scopes(facts, calls);
    let index = CallableFileIndex::from_facts(facts);
    let mut by_caller: HashMap<
        Option<crate::codebase::dependencies::extract::CallableId>,
        Vec<ReachabilityTransition>,
    > = HashMap::new();
    for &(caller, callee) in &facts.immediate_calls {
        by_caller
            .entry(caller)
            .or_default()
            .push(ReachabilityTransition {
                callee,
                requires_constructed_caller: false,
                constructs_callee: false,
            });
    }
    for call in calls.iter().filter(|call| {
        // A callback passed to an executing call can run during evaluation.
        // Merely returning a closure only establishes a dependency.
        !call.is_callback
            || (call.invocation == InvocationKind::Membership && call.callee == "constructor")
            || call.invocation == InvocationKind::Construct
            || (call.invocation == InvocationKind::Callback
                && match roots {
                    ImportRoots::Evaluation => {
                        facts.callback_arguments.binary_search(&call.offset).is_ok()
                    }
                    // A test body is a module-level callback, and what it
                    // reads is an input of the test.
                    ImportRoots::Resource => {
                        facts.uncalled_closures.binary_search(&call.offset).is_err()
                    }
                    _ => {
                        (call.caller.is_some() || !call.callee.starts_with("<anonymous:"))
                            && (roots != ImportRoots::Exported
                                || facts.uncalled_closures.binary_search(&call.offset).is_err())
                    }
                })
    }) {
        let Some(callee) = reachable_callee_scope(facts, call, &known_scopes, &index) else {
            continue;
        };
        by_caller
            .entry(call.caller_id)
            .or_default()
            .push(ReachabilityTransition {
                callee,
                requires_constructed_caller: call.invocation == InvocationKind::Membership
                    || (call.is_callback && call.invocation == InvocationKind::Construct),
                constructs_callee: call.invocation == InvocationKind::Construct,
            });
    }

    let mut reachable = HashSet::new();
    let mut visited = HashSet::new();
    let mut queue: VecDeque<(crate::codebase::dependencies::extract::CallableId, bool)> = by_caller
        .get(&None)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|transition| !transition.requires_constructed_caller)
        .map(|transition| (transition.callee, transition.constructs_callee))
        .collect();
    if matches!(roots, ImportRoots::Exported | ImportRoots::Resource) {
        queue.extend(facts.callable_scope_ids.iter().filter_map(|(id, scope)| {
            // A consumer can construct an exported subclass, including its base.
            exported_function_scope(facts, Some(scope), Some(*id))
                .then_some((*id, facts.class_scopes.contains(scope)))
        }));
    }
    while let Some((function, constructed)) = queue.pop_front() {
        if !visited.insert((function, constructed)) {
            continue;
        }
        reachable.insert(function);
        if let Some(callees) = by_caller.get(&Some(function)) {
            for transition in callees {
                if !transition.requires_constructed_caller || constructed {
                    queue.push_back((transition.callee, transition.constructs_callee));
                }
            }
        }
    }
    reachable
}

fn reachable_callee_scope(
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    call: &FunctionCall,
    known_scopes: &HashSet<String>,
    index: &CallableFileIndex,
) -> Option<crate::codebase::dependencies::extract::CallableId> {
    use crate::codebase::dependencies::extract::CallTargetIdentity;

    if let Some(id) = constructor_bridge_id(call) {
        return Some(id);
    }

    // Canonical immutable aliases win over the raw syntactic classification:
    // a declaration prepass can prove the alias is locally bound before its
    // target has been visited, but only resolution proves which function runs.
    if let Some(resolved) = index.resolve_alias(
        call.caller.as_deref(),
        call.callee_binding_scope,
        &call.callee,
        call.offset,
        call.caller_id,
        call.invocation,
    ) {
        if let Some(id) = resolved.callable_id {
            return Some(id);
        }
        let scope = resolve_callee_scope(call.caller.as_deref(), &resolved.callee, known_scopes);
        if known_scopes.contains(&scope) {
            return callable_id_for_scope(facts, index, &scope, call.callee_binding_scope);
        }
    }

    if let Some(id) = index
        .resolve_this_member(
            call.caller.as_deref(),
            call.caller_id,
            &call.callee,
            call.invocation,
        )
        .and_then(|resolved| resolved.callable_id)
    {
        return Some(id);
    }

    if call.target_identity == CallTargetIdentity::RepositoryFunction {
        if let Some(id) = index
            .resolve_class_binding(call.callee_binding_scope, &call.callee, call.invocation)
            .and_then(|resolved| resolved.callable_id)
        {
            return Some(id);
        }
        let scope = resolve_callee_scope(call.caller.as_deref(), &call.callee, known_scopes);
        return callable_id_for_scope(facts, index, &scope, call.callee_binding_scope);
    }

    None
}

fn resolve_callee_scope(
    caller: Option<&str>,
    target_function: &str,
    known_scopes: &HashSet<String>,
) -> String {
    if known_scopes.contains(target_function) {
        return target_function.to_string();
    }
    // The import extractor records top-level member invocations as `api.load`,
    // while nested callable scopes use slash-separated names (`api/load`).
    // Normalize only when that exact canonical scope is known.
    let dotted = target_function.replace('.', "/");
    if known_scopes.contains(&dotted) {
        return dotted;
    }
    if let Some(caller) = caller {
        let nested_member = format!("{caller}/{dotted}");
        if known_scopes.contains(&nested_member) {
            return nested_member;
        }
        let nested = format!("{caller}/{target_function}");
        if known_scopes.contains(&nested) {
            return nested;
        }
        let mut parent = caller;
        while let Some((scope, _)) = parent.rsplit_once('/') {
            let sibling = format!("{scope}/{target_function}");
            if known_scopes.contains(&sibling) {
                return sibling;
            }
            parent = scope;
        }
    }
    target_function.to_string()
}
