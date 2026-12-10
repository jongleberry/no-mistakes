pub(super) fn incoming_inputs(
    sites: &[ResolvedCallSite],
    constructors: &ConstructorRoutes,
    indexes: &CallableResolutionIndexes,
    facts: &dyn TsFactLookup,
) -> ParameterInputs {
    incoming_inputs_iter(sites.iter(), constructors, indexes, facts)
}

pub(super) fn incoming_inputs_iter<'a>(
    sites: impl Iterator<Item = &'a ResolvedCallSite>,
    constructors: &ConstructorRoutes,
    indexes: &CallableResolutionIndexes,
    facts: &dyn TsFactLookup,
) -> ParameterInputs {
    let mut incoming: ParameterInputs = fx_map();
    for site in sites {
        if site.invocation == InvocationKind::Membership {
            continue;
        }
        for target in site.target_nodes() {
            let target = constructors::invocation_target(constructors, site.invocation, target);
            if let NodeId::Symbol {
                file,
                callable_id: Some(id),
                ..
            } = target
            {
                incoming
                    .entry((file.to_path_buf(), *id))
                    .or_default()
                    .push(ParameterInput::from_site(site, indexes, facts));
            }
        }
    }
    incoming
}
