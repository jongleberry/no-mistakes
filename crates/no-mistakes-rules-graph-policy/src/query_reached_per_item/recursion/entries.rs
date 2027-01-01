use super::{classify, EffectCheck, NodeId, Retry, TsFactLookup};
use no_mistakes_core::codebase::dependencies::extract::{InvocationKind, RecursionFacts};
use no_mistakes_core::codebase::dependencies::graph::ResolvedCallSite;

// Only a unique direct self-edge can use the next two guard evaluations.
// Inspect the original argument positions of resolved callers, never a
// callback adapter or an ambiguous dispatch.
pub(super) fn counter_retry(
    ctx: &EffectCheck<'_>,
    owner: &NodeId,
    site: &ResolvedCallSite,
    facts: &RecursionFacts,
) -> Option<Retry> {
    let counter = facts.counters.get(&site.offset)?;
    let mut result = None;
    let files = ctx
        .graph
        .dependents_of_node(owner)?
        .iter()
        .map(|(node, _)| node)
        .filter_map(NodeId::as_file)
        .collect::<std::collections::BTreeSet<_>>();
    for entry in files
        .into_iter()
        .flat_map(|file| ctx.graph.call_sites_in_file(file))
    {
        if (entry.file == site.file && entry.offset == site.offset)
            || !entry.target_nodes().any(|node| node == owner)
        {
            continue;
        }
        let value = ctx.facts.get_ts_facts(&entry.file).and_then(|file| {
            let args = &file.recursion_facts;
            if entry.invocation != InvocationKind::Call
                || !entry.is_reachable(file)
                || classify::known_target(entry) != Some(owner)
            {
                return None;
            }
            if args
                .arities
                .get(&entry.offset)
                .is_some_and(|n| *n <= counter.index)
            {
                counter.default
            } else {
                args.numbers.get(&(entry.offset, counter.index)).copied()
            }
        });
        match value.map(|n| counter.classify(n)) {
            Some(Retry::Enabled) => return Some(Retry::Enabled),
            Some(Retry::Disabled) => {
                result.get_or_insert(Retry::Disabled);
            }
            _ => result = Some(Retry::Unknown),
        }
    }
    result.or_else(|| {
        counter
            .default
            .map(|n| counter.classify(n))
            .filter(|r| *r == Retry::Disabled)
    })
}
