struct NamespaceWrites {
    names: std::collections::BTreeSet<String>,
    dynamic: Vec<ExtendedWrite>,
    builtins: Vec<ExtendedWrite>,
}

fn record_namespace_mutations(
    graph: &DepGraph,
    facts: &CheckFactMap,
    ts: &TsFileFacts,
    target: &Path,
    local: &str,
    mutated: &mut MutatedExports,
) {
    let mut writes = collect_namespace_writes(ts, local);
    if !writes.dynamic.is_empty() {
        if let Some(target_ts) = usable_ts(facts, target) {
            writes
                .names
                .extend(target_ts.exported_bindings.iter().map(|b| b.exported.clone()));
        }
    }
    for member in &writes.names {
        let Some(canon) = resolve_exported_value(graph, facts, target, member, 0) else {
            continue;
        };
        let paths = namespace_member_paths(ts, local, member, &writes);
        if !paths.is_empty() {
            mutated.extended.entry(canon).or_default().extend(paths);
        }
    }
}

fn collect_namespace_writes(ts: &TsFileFacts, local: &str) -> NamespaceWrites {
    let mut names = std::collections::BTreeSet::new();
    let mut dynamic = Vec::new();
    for history in histories(ts, local, 0) {
        names.extend(history.members.keys().cloned());
        if let Some(own) = history.assigned.as_deref() {
            names.extend(own.members.keys().cloned());
            if history.has_non_data_assignment && own.dynamic.is_some() {
                dynamic.push((Vec::new(), None));
            }
        }
        if let Some(child) = history.dynamic.as_deref() {
            collect_extended_paths(child, &mut Vec::new(), &mut dynamic);
        }
    }
    let builtins: Vec<_> = builtin_mutator_writes(ts, local, 0).collect();
    for (target, key) in &builtins {
        match (target.first().map(Option::as_deref), key.as_deref()) {
            (Some(Some(member)), _) | (None, Some(member)) => {
                names.insert(member.to_string());
            }
            (None, None) => dynamic.push((Vec::new(), None)),
            (Some(None), _) => dynamic.push((target[1..].to_vec(), key.clone())),
        }
    }
    NamespaceWrites {
        names,
        dynamic,
        builtins,
    }
}

fn namespace_member_paths(
    ts: &TsFileFacts,
    local: &str,
    member: &str,
    writes: &NamespaceWrites,
) -> Vec<ExtendedWrite> {
    let mut paths = writes.dynamic.clone();
    for history in histories(ts, local, 0) {
        if let Some(child) = history.members.get(member) {
            collect_extended_paths(child, &mut Vec::new(), &mut paths);
        }
        if history.has_non_data_assignment && assigned_touches(history, Some(member)) {
            paths.push((Vec::new(), None));
        }
    }
    for (target, key) in &writes.builtins {
        if target.first().and_then(Option::as_deref) == Some(member) {
            paths.push((target[1..].to_vec(), key.clone()));
        } else if target.is_empty() && key.as_deref() == Some(member) {
            paths.push((Vec::new(), None));
        }
    }
    paths
}
