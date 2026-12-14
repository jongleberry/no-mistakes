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

fn is_javascript_file(path: &std::path::Path) -> bool {
    oxc_span::SourceType::from_path(path).is_ok_and(|source| source.is_javascript())
}
