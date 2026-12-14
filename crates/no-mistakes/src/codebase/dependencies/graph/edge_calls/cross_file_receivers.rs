type SubclassEntry = (std::path::PathBuf, String, CallableId);
type SubclassMap = FxHashMap<(std::path::PathBuf, CallableId), Vec<SubclassEntry>>;

struct CrossFileOverrideCollect<'a> {
    base_file: &'a std::path::Path,
    member: &'a str,
    is_private: bool,
    source_node: NodeId,
    interner: &'a PathInterner,
    known: Vec<ResolvedCallCandidate>,
    has_unknown: bool,
}

fn project_cross_file_receivers(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    indexes: &CallableResolutionIndexes,
    pass: &mut CallPass,
) {
    let Some(subclasses) = build_subclass_map(&pass.constructor_bases) else {
        return;
    };
    let mut extra_edges = Vec::new();
    for site in &mut pass.sites {
        extend_site_with_cross_file_overrides(
            site,
            &subclasses,
            edge_inputs,
            facts,
            indexes,
            &mut extra_edges,
        );
    }
    pass.edges.extend(extra_edges);
}

fn build_subclass_map(constructor_bases: &[(NodeId, NodeId)]) -> Option<SubclassMap> {
    let mut has_cross_file = false;
    let mut map: SubclassMap = fx_map();
    for (derived, base) in constructor_bases {
        let (
            NodeId::Symbol {
                file: child_file,
                symbol: child_scope,
                callable_id: Some(child_id),
            },
            NodeId::Symbol {
                file: base_file,
                callable_id: Some(base_id),
                ..
            },
        ) = (derived, base)
        else {
            continue;
        };
        has_cross_file |= child_file != base_file;
        map.entry((base_file.to_path_buf(), *base_id))
            .or_default()
            .push((child_file.to_path_buf(), child_scope.to_string(), *child_id));
    }
    if !has_cross_file {
        return None;
    }
    for children in map.values_mut() {
        children.sort();
        children.dedup();
    }
    Some(map)
}

fn extend_site_with_cross_file_overrides(
    site: &mut ResolvedCallSite,
    subclasses: &SubclassMap,
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    indexes: &CallableResolutionIndexes,
    edges: &mut Vec<Edge>,
) {
    let Some((owner_id, caller, member, is_private)) =
        cross_file_receiver_site(site, subclasses, facts, indexes)
    else {
        return;
    };
    let mut collect = CrossFileOverrideCollect {
        base_file: &site.file,
        member,
        is_private,
        source_node: site.source_node(&edge_inputs.interner),
        interner: &edge_inputs.interner,
        known: Vec::new(),
        has_unknown: false,
    };
    walk_cross_file_descendants(
        owner_id,
        caller,
        subclasses,
        facts,
        indexes,
        &mut collect,
        edges,
    );
    if !collect.known.is_empty() || (collect.has_unknown && !site.has_unknown_target()) {
        merge_receiver_alternatives(site, collect.known, collect.has_unknown);
    }
}

fn cross_file_receiver_site<'a>(
    site: &'a ResolvedCallSite,
    subclasses: &SubclassMap,
    facts: &dyn TsFactLookup,
    indexes: &CallableResolutionIndexes,
) -> Option<(CallableId, String, &'a str, bool)> {
    if site.invocation != InvocationKind::Call {
        return None;
    }
    let member = site
        .source_callee
        .strip_prefix("this.")
        .filter(|member| !member.is_empty() && !member.contains('.') && !member.starts_with('#'))?;
    if !matches!(
        site.target,
        ResolvedCallTarget::RepositoryFunction { .. } | ResolvedCallTarget::Alternatives(_)
    ) {
        return None;
    }
    let base_index = indexes.file(facts, &site.file)?;
    if site
        .caller_id
        .is_some_and(|id| base_index.iteration_receivers.contains_key(&id))
    {
        return None;
    }
    let Some((owner, false, caller)) =
        base_index.enclosing_this_class(site.caller.as_deref(), site.caller_id)
    else {
        return None;
    };
    if !subclasses.contains_key(&(site.file.clone(), owner.class_id)) {
        return None;
    }
    let is_private = base_index.private_instance_method(owner, member);
    Some((owner.class_id, caller.to_owned(), member, is_private))
}

include!("cross_file_receivers/overrides.rs");
