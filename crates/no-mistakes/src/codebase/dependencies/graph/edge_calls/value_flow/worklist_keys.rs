fn function_keys(site: &ResolvedCallSite) -> impl Iterator<Item = FunctionKey> + '_ {
    site.target_nodes().filter_map(move |node| {
        if site.invocation == InvocationKind::Membership {
            return None;
        }
        match node {
            NodeId::Symbol {
                file,
                callable_id: Some(id),
                ..
            } => Some((file.to_path_buf(), *id)),
            _ => None,
        }
    })
}
fn site_argument(
    site: &ResolvedCallSite,
    indexes: &CallableResolutionIndexes,
    facts: &dyn TsFactLookup,
) -> ParameterInput {
    ParameterInput::from_site(site, indexes, facts)
}
