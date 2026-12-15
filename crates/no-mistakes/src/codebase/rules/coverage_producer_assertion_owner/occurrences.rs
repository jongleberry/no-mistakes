use super::{ResolvedCallSite, NodeId, TsFactLookup, Path};

pub(super) fn source(site: &ResolvedCallSite) -> NodeId {
    match (site.caller.as_deref(), site.caller_id) {
        (None, _) => NodeId::file(&site.file),
        (Some(symbol), Some(id)) => NodeId::callable(&site.file, symbol, id),
        (Some(symbol), None) => NodeId::symbol(&site.file, symbol),
    }
}

pub(super) fn eligible(site: &ResolvedCallSite, facts: &dyn TsFactLookup) -> bool {
    // Canonical collection verifies class ownership for constructor membership;
    // its bridge executes on construction, unlike reference-only callbacks/members.
    let bridge = crate::codebase::dependencies::graph::is_constructor_bridge(
        site.invocation,
        &site.source_callee,
    );
    if !bridge
        && !site.is_unresolved_inline_accessor()
        && !matches!(
            site.invocation,
            crate::codebase::dependencies::extract::InvocationKind::Call
                | crate::codebase::dependencies::extract::InvocationKind::Construct
        )
    {
        return false;
    }
    facts
        .get_ts_facts(&site.file)
        .is_some_and(|facts| !failed(facts) && (bridge || site.is_reachable(facts)))
}

pub(super) fn generator(node: &NodeId, facts: &dyn TsFactLookup) -> bool {
    matches!(node, NodeId::Symbol { file, callable_id: Some(id), .. }
        if facts.get_ts_facts(file).is_some_and(|file| file.value_flow.generator_callables.contains(id)))
}

pub(super) fn failed(facts: &crate::codebase::ts_source::facts::TsFileFacts) -> bool {
    facts.parse_error.is_some() || facts.operational_error.is_some() || facts.fatal_parse_error
}

pub(super) fn unavailable(file: &Path, facts: &dyn TsFactLookup) -> bool {
    facts.get_ts_facts(file).is_none_or(failed)
}
