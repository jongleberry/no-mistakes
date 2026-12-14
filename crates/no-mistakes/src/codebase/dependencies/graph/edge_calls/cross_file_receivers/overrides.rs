fn walk_cross_file_descendants(
    seed: &ReceiverSiteSeed<'_>,
    subclasses: &SubclassMap,
    facts: &dyn TsFactLookup,
    indexes: &CallableResolutionIndexes,
    collect: &mut CrossFileOverrideCollect<'_>,
    edges: &mut Vec<Edge>,
) {
    let mut pending = vec![(
        collect.base_file.to_path_buf(),
        seed.owner_id,
        seed.caller.clone(),
        seed.entry_access,
    )];
    let mut visited = fx_set();
    while let Some((cur_file, cur_id, entry, access)) = pending.pop() {
        if !visited.insert((cur_file.clone(), cur_id, entry.clone(), access)) {
            continue;
        }
        let Some(children) = subclasses.get(&(cur_file, cur_id)) else {
            continue;
        };
        for (child_file, child_scope, child_id) in children {
            let (Some(child_facts), Some(child_index)) =
                (facts.get_ts_facts(child_file), indexes.file(facts, child_file))
            else {
                continue;
            };
            let next_entries = cross_file_next_entries(
                child_facts,
                &child_index,
                *child_id,
                child_scope,
                &entry,
                access,
            );
            if next_entries.is_empty() {
                continue;
            }
            for (next, next_access) in next_entries {
                pending.push((child_file.clone(), *child_id, next, next_access));
            }
            let applies = if collect.is_private {
                is_javascript_file(child_file)
            } else {
                child_file != collect.base_file
            };
            if applies {
                record_child_member_override(
                    child_file,
                    &child_index,
                    *child_id,
                    child_scope,
                    collect,
                    edges,
                );
            }
        }
    }
}

fn cross_file_next_entries(
    child_facts: &TsFileFacts,
    child_index: &CallableFileIndex,
    child_id: CallableId,
    child_scope: &str,
    entry: &str,
    entry_access: (bool, bool),
) -> Vec<(String, (bool, bool))> {
    let mut next = Vec::new();
    let has_field = |name: &str| {
        child_index
            .initialized_fields
            .get(&child_id)
            .is_some_and(|names| names.contains(name))
    };
    if entry == "constructor"
        || (!has_field(entry)
            && !child_index.has_class_instance_accessor(child_id, child_scope, entry)
            && child_index.class_instance_member_id(child_id, child_scope, entry).is_none())
    {
        next.push((entry.to_owned(), entry_access));
    }
    let prefix = format!("{child_scope}/");
    let calls = child_facts.function_calls.iter().map(|call| (call, None));
    let super_reads = child_facts
        .receiver_dispatch
        .super_access
        .iter()
        .map(|(&index, &access)| (&child_facts.symbol_references[index], Some(access)));
    for (call, super_access) in calls.chain(super_reads) {
        if call.callee.strip_prefix("super.") != Some(entry) {
            continue;
        }
        let matches = match super_access {
            None => call.invocation == InvocationKind::Call,
            Some((read, write)) => (read && entry_access.0) || (write && entry_access.1),
        };
        if !matches {
            continue;
        }
        if let Some((class, is_static, _)) =
            child_index.enclosing_this_class(call.caller.as_deref(), call.caller_id)
        {
            if is_static || class.class_id != child_id {
                continue;
            }
        }
        let Some(delegate) = call
            .caller
            .as_deref()
            .and_then(|caller| caller.strip_prefix(&prefix))
            .map(|rest| rest.split('/').next().unwrap_or(rest))
        else {
            continue;
        };
        let is_instance = delegate == "constructor"
            || has_field(delegate)
            || child_index.class_instance_member_id(child_id, child_scope, delegate).is_some()
            || child_index.has_class_instance_accessor(child_id, child_scope, delegate);
        if is_instance && !next.iter().any(|(name, _)| name == delegate) {
            next.push((delegate.to_owned(), accessor_kinds(child_facts, child_id, delegate)));
        }
    }
    next
}

fn record_child_member_override(
    child_file: &std::path::Path,
    child_index: &CallableFileIndex,
    child_id: CallableId,
    child_scope: &str,
    collect: &mut CrossFileOverrideCollect<'_>,
    edges: &mut Vec<Edge>,
) {
    let member = collect.member;
    if child_index.has_class_instance_accessor(child_id, child_scope, member) {
        collect.has_unknown = true;
        if let Some(id) = child_index.class_instance_getter_id(child_id, child_scope, member) {
            let scope = format!("{child_scope}/{member}");
            let node = NodeId::callable_in(collect.interner, child_file, scope, id);
            edges.push((collect.source_node.clone(), node, EdgeKind::Call));
        }
        return;
    }
    if let Some(id) = child_index.class_instance_member_id(child_id, child_scope, member) {
        collect.has_unknown |= collect.is_private;
        let scope = format!("{child_scope}/{member}");
        let node = NodeId::callable_in(collect.interner, child_file, scope.clone(), id);
        edges.push((collect.source_node.clone(), node.clone(), EdgeKind::Call));
        collect.known.push(ResolvedCallCandidate {
            target: KnownCallTarget::RepositoryFunction {
                file: child_file.to_path_buf(),
                scope,
            },
            node: Some(node),
        });
        return;
    }
    let exported = child_index.exported_scopes.contains(child_scope)
        || child_index
            .class_binding_by_id(child_id)
            .and_then(|class| class.receiver.as_deref())
            .is_some_and(|receiver| receiver.exported);
    let field_override = !collect.direct_base_constructor
        && child_index
            .initialized_fields
            .get(&child_id)
            .is_some_and(|names| names.contains(member));
    if field_override || (collect.is_private && exported) {
        collect.has_unknown = true;
    }
}

fn merge_receiver_alternatives(
    site: &mut ResolvedCallSite,
    mut known: Vec<ResolvedCallCandidate>,
    has_unknown: bool,
) {
    let combined_unknown = has_unknown || site.has_unknown_target();
    match &site.target {
        ResolvedCallTarget::RepositoryFunction { file, scope } => {
            known.push(ResolvedCallCandidate {
                target: KnownCallTarget::RepositoryFunction {
                    file: file.clone(),
                    scope: scope.clone(),
                },
                node: site.target_node.take(),
            });
        }
        ResolvedCallTarget::Alternatives(existing) => {
            known.extend(existing.known.iter().cloned());
        }
        _ => return,
    }
    site.target = ResolvedCallTarget::Alternatives(
        ResolvedCallAlternatives::new(known, combined_unknown).into(),
    );
}
