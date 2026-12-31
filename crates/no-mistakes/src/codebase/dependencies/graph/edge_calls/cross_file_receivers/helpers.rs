fn enclosing_accessor_kind(
    index: &CallableFileIndex,
    class_id: CallableId,
    class_scope: &str,
    member: &str,
    caller_id: Option<CallableId>,
) -> (bool, bool) {
    let Some(ids) = index.scope_ids_by_display.get(&format!("{class_scope}/{member}")) else {
        return (false, false);
    };
    let mut best: Option<(CallableId, InvocationKind)> = None;
    for &id in ids {
        let Some(&(owner, kind)) = index.instance_members.get(&id) else {
            continue;
        };
        if owner != class_id || !matches!(kind, InvocationKind::Get | InvocationKind::Set) {
            continue;
        }
        if caller_id.is_some_and(|caller| id <= caller) && best.is_none_or(|(prev, _)| id > prev) {
            best = Some((id, kind));
        }
    }
    match best.map(|(_, kind)| kind) {
        Some(InvocationKind::Get) => (true, false),
        Some(InvocationKind::Set) => (false, true),
        _ => (false, false),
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
                node: site.target_node.take().map(|n| *n),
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

fn is_javascript_file(path: &std::path::Path) -> bool {
    oxc_span::SourceType::from_path(path).is_ok_and(|source| source.is_javascript())
}

fn step_child_override(
    (child_file, child_scope, child_id): &SubclassEntry,
    entry: &str,
    access: (bool, bool),
    facts: &dyn TsFactLookup,
    indexes: &CallableResolutionIndexes,
    collect: &mut CrossFileOverrideCollect<'_>,
    edges: &mut Vec<Edge>,
) -> Vec<(String, (bool, bool))> {
    let (Some(child_facts), Some(child_index)) =
        (facts.get_ts_facts(child_file), indexes.file(facts, child_file))
    else {
        return Vec::new();
    };
    let next_entries =
        cross_file_next_entries(child_facts, &child_index, *child_id, child_scope, entry, access);
    if next_entries.is_empty() {
        return Vec::new();
    }
    let applies = if collect.is_private {
        is_javascript_file(child_file)
    } else {
        child_file != collect.base_file
    };
    if applies {
        record_child_member_override(child_file, &child_index, *child_id, child_scope, collect, edges);
    }
    next_entries
}
