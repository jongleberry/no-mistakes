use super::{invocation_argument, CallableId, GraphEdgeBuildInputs, TsFactLookup, ImportResolution, CallableResolutionIndexes, CallPass, ResolvedCallSite, refine, ParallelIterator, FxHashMap, fx_map, NodeId, ValueFlowResolution, FlowValue, AssertionMember, ForwardedAssertionSite, ValueCall, TsFileFacts, AssertionInput, apply_value, ForwardedTableInput, AssertionCallSites, ConstructorRoutes, InvocationKind, FxHashSet, fx_set, constructors, ResolvedCallTarget, ValueParameter, CallableFileIndex, Edge, EdgeKind, ValueExpression, ParameterCache, execution_phases, ParameterInputs, ValueInputs, IntoParallelRefIterator, CallSiteResolution, IntoParallelRefMutIterator};

#[path = "builtin_callback_worklist.rs"]
mod worklist;
#[path = "forwarded_callbacks.rs"]
mod forwarded;
use forwarded::project_forwarded_callbacks;

pub(in super::super) fn project_builtin_callbacks(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    indexes: &CallableResolutionIndexes,
    pass: &mut CallPass,
) {
    let prepared: Vec<_> = inputs
        .graph_files
        .import_sources(Some(facts))
        .par_iter()
        .filter_map(|path| {
        let file = facts.get_ts_facts(path)?;
        if !file.builtin_callback_calls.values().any(|proof| {
            proof.as_ref().is_some_and(|positions| !positions.is_empty())
        }) && !file.value_flow.calls.iter().any(|call| {
            matches!(call.source_callee.as_str(), "setTimeout" | "setInterval" | "setImmediate")
        }) && file.value_flow.for_of.calls.is_empty() {
            return None;
        }
        let base = indexes.file(facts, path)?;
        let mut owner = (*base).clone();
        owner.prepare_builtin_callbacks(file);
        (!owner.values.builtin_callbacks.is_empty() || !owner.values.native_callbacks.is_empty())
            .then(|| (path.clone(), std::sync::Arc::new(owner)))
    }).collect();
    if prepared.is_empty() {
        project_forwarded_callbacks(inputs, facts, resolver, indexes, pass);
        return;
    }
    let owner_indexes = CallableResolutionIndexes {
        files: std::sync::Arc::new(dashmap::DashMap::default()),
        namespace_roots: indexes.namespace_roots.clone(),
        external_namespaces: true,
        ..Default::default()
    };
    for entry in indexes.files.iter() {
        owner_indexes
            .files
            .insert(entry.key().clone(), entry.value().clone());
    }
    for (path, owner) in &prepared {
        owner_indexes.files.insert(path.clone(), owner.clone());
    }
    let target_files: Vec<_> = prepared.par_iter().map(|(path, owner)| {
        let resolution = CallSiteResolution {
            edge_inputs: inputs,
            facts,
            resolver,
            indexes: &owner_indexes,
            path,
            interned_file: inputs.interner.intern_path(path),
            index: owner,
            namespaces_in_repo: false,
            escapes: Default::default(),
            opaque_external_members: Default::default(),
            call_prerequisites: Default::default(),
        };
        let sites = owner.values.builtin_callbacks.iter()
            .map(|call| resolution.resolve(call).1)
            .collect::<Vec<_>>();
        (sites, resolution.call_prerequisites.take(), resolution.opaque_external_members.take())
    }).collect();
    let mut sites = Vec::new();
    for ((path, _), (file_sites, prerequisites, opaque)) in prepared.iter().zip(target_files) {
        sites.extend(file_sites);
        for (offset, sources) in prerequisites {
            pass.call_prerequisites
                .calls
                .entry(path.clone()).or_default()
                .entry(offset).or_default().extend(sources);
        }
        for (offset, members) in opaque {
            pass.opaque_external_members
                .entry(path.clone()).or_default()
                .entry(offset).or_default().extend(members);
        }
    }
    let forwarded = prepared.iter().any(|(_, owner)| !owner.values.forwarded_callbacks.is_empty());
    if forwarded {
        sites = worklist::refine_callbacks(inputs, facts, resolver, &owner_indexes, pass, sites);
    } else if !sites.is_empty() {
        let incoming = refine::incoming_inputs(&pass.sites, &pass.constructor_routes, indexes, facts);
        let phases = execution_phases::ModuleWriterPhases::default();
        let cache = ParameterCache::for_callback_ownership();
        sites.par_iter_mut().for_each(|site| {
            if site.target_node.is_some() { return; }
            refine::refine_site_in_place(
                inputs, facts, resolver, &owner_indexes, site,
                ValueInputs {
                    module_writer_phases: &phases,
                    cache: &cache,
                    incoming: &incoming,
                    supers: &pass.super_constructors,
                    replacements: None,
                },
                true,
            );
        });
    }
    sites.retain(|site| site.invocation != InvocationKind::Call || !site.targets().is_empty());
    for site in &sites {
        // Worklist refinement may pool callback arguments. Only the supplying
        // invocation publishes the direct parameter's assertion-owner edge.
        if forwarded::invoked_parameter(site, facts, &owner_indexes).is_some()
            || !facts.get_ts_facts(&site.file).is_some_and(|file| forwarded::assertion_execution_site(site, file))
        {
            continue;
        }
        for target in site.target_nodes().filter(|target| !forwarded::is_generator_target(target, facts)) {
            pass.assertion_edges.push((
                site.source_node(&inputs.interner),
                target.clone(),
                EdgeKind::AssertionOwner,
            ));
        }
    }
    pass.assertion_sites.sites.extend(sites);
    project_forwarded_callbacks(inputs, facts, resolver, &owner_indexes, pass);
}
