type SubclassEntry = (std::path::PathBuf, String, CallableId);
type SubclassMap = FxHashMap<(std::path::PathBuf, CallableId), Vec<SubclassEntry>>;

struct SubclassGraph {
    direct: SubclassMap,
    chains: DynamicChainMap,
}

impl SubclassGraph {
    fn has_descendants(&self, file: &std::path::Path, id: CallableId) -> bool {
        let key = (file.to_path_buf(), id);
        self.direct.contains_key(&key) || self.chains.contains_key(&key)
    }
}

struct CrossFileOverrideCollect<'a> {
    base_file: &'a std::path::Path,
    member: &'a str,
    is_private: bool,
    direct_base_constructor: bool,
    source_node: NodeId,
    interner: &'a PathInterner,
    known: Vec<ResolvedCallCandidate>,
    has_unknown: bool,
}

struct ReceiverSiteSeed<'a> {
    owner_id: CallableId,
    caller: String,
    member: &'a str,
    is_private: bool,
    direct_base_constructor: bool,
    entry_access: (bool, bool),
}

fn project_cross_file_receivers(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    indexes: &CallableResolutionIndexes,
    pass: &mut CallPass,
) {
    let Some(subclasses) =
        build_subclass_graph(edge_inputs, facts, resolver, indexes, &pass.constructor_bases)
    else {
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

fn build_subclass_graph(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    indexes: &CallableResolutionIndexes,
    constructor_bases: &[(NodeId, NodeId)],
) -> Option<SubclassGraph> {
    let mut has_cross_file = false;
    let mut direct: SubclassMap = fx_map();
    let mut static_derived = fx_set();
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
        static_derived.insert((child_file.to_path_buf(), *child_id));
        direct
            .entry((base_file.to_path_buf(), *base_id))
            .or_default()
            .push((child_file.to_path_buf(), child_scope.to_string(), *child_id));
    }
    let (chains, dynamic_cross_file) =
        collect_dynamic_chains(edge_inputs, facts, resolver, indexes, &static_derived);
    if !(has_cross_file || dynamic_cross_file) {
        return None;
    }
    for children in direct.values_mut() {
        children.sort();
        children.dedup();
    }
    Some(SubclassGraph { direct, chains })
}

fn extend_site_with_cross_file_overrides(
    site: &mut ResolvedCallSite,
    subclasses: &SubclassGraph,
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    indexes: &CallableResolutionIndexes,
    edges: &mut Vec<Edge>,
) {
    let Some(seed) = cross_file_receiver_site(site, subclasses, facts, indexes) else {
        return;
    };
    let mut collect = CrossFileOverrideCollect {
        base_file: &site.file,
        member: seed.member,
        is_private: seed.is_private,
        direct_base_constructor: seed.direct_base_constructor,
        source_node: site.source_node(&edge_inputs.interner),
        interner: &edge_inputs.interner,
        known: Vec::new(),
        has_unknown: false,
    };
    walk_cross_file_descendants(
        &seed,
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
    subclasses: &SubclassGraph,
    facts: &dyn TsFactLookup,
    indexes: &CallableResolutionIndexes,
) -> Option<ReceiverSiteSeed<'a>> {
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
    if !subclasses.has_descendants(&site.file, owner.class_id) {
        return None;
    }
    let direct_base_constructor = caller == "constructor"
        && site
            .caller
            .as_deref()
            .and_then(|scope| scope.strip_prefix(&owner.scope))
            == Some("/constructor");
    let entry_access =
        enclosing_accessor_kind(&base_index, owner.class_id, &owner.scope, caller, site.caller_id);
    Some(ReceiverSiteSeed {
        owner_id: owner.class_id,
        caller: caller.to_owned(),
        member,
        is_private: base_index.private_instance_method(owner, member),
        direct_base_constructor,
        entry_access,
    })
}

include!("cross_file_receivers/dynamic_bases.rs");
include!("cross_file_receivers/dynamic_bases_callees.rs");
include!("cross_file_receivers/dynamic_bases_helpers.rs");
include!("cross_file_receivers/helpers.rs");
include!("cross_file_receivers/overrides.rs");
