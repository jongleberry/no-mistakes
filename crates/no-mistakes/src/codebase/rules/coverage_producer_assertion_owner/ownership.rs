use super::{NodeId, config, KnownCallTargetRef, Path, Options, DepGraph, TsFactLookup, Result, RuleDef, EdgeKind, FxHashMap, generator, unavailable, source, eligible};
pub(super) struct Contract {
    pub from: NodeId,
    pub to: NodeId,
    pub via: config::Import,
}
impl Contract {
    pub(super) fn matches_member(&self, helper: &NodeId, target: KnownCallTargetRef<'_>) -> bool {
        self.from == *helper && self.via.matches_target(target)
    }
}

pub(super) fn resolve(
    root: &Path,
    options: &Options,
    graph: &DepGraph,
    facts: &dyn TsFactLookup,
) -> Result<Vec<Contract>> {
    options
        .ownership
        .iter()
        .map(|contract| {
            Ok(Contract {
                from: contract.producer.resolve(root, graph, facts)?,
                to: contract.owner.resolve(root, graph, facts)?,
                via: contract.via.clone(),
            })
        })
        .collect()
}
/// One typed relationship per real configured dispatch; never a second call graph.
pub(crate) fn ownership_edges(
    root: &Path,
    applications: &[RuleDef],
    graph: &DepGraph,
    facts: &dyn TsFactLookup,
) -> Result<Vec<(NodeId, NodeId, EdgeKind)>> {
    let mut edges = Vec::new();
    let mut by_helper: FxHashMap<NodeId, Vec<Contract>> = FxHashMap::default();
    for application in applications {
        let options: Options = application.try_rule_options()?;
        options.validate()?;
        for contract in resolve(root, &options, graph, facts)? {
            if generator(&contract.from, facts)
                || generator(&contract.to, facts)
                || unavailable(contract.from.as_file().expect("callable file"), facts)
                || unavailable(contract.to.as_file().expect("callable file"), facts)
            {
                continue;
            }
            if graph
                .call_sites_in_file(contract.from.as_file().expect("callable file"))
                .iter()
                .any(|site| {
                    source(site) == contract.from
                        && eligible(site, facts)
                        && !site.target_nodes().any(|target| generator(target, facts))
                        && contract.via.matches(site)
                })
            {
                edges.push((
                    contract.from.clone(),
                    contract.to.clone(),
                    EdgeKind::AssertionOwner,
                ));
            }
            by_helper
                .entry(contract.from.clone())
                .or_default()
                .push(contract);
        }
    }
    if !by_helper.is_empty() {
        project_table_owners(graph, &by_helper, &mut edges);
    }
    Ok(edges)
}

// Forwarded sites already exclude unreachable invocations. Only the caller
// supplying this table can claim the relationship, even for a shared helper.
fn project_table_owners(
    graph: &DepGraph,
    by_helper: &FxHashMap<NodeId, Vec<Contract>>,
    edges: &mut Vec<(NodeId, NodeId, EdgeKind)>,
) {
    for caller in graph
        .resolved_call_sites()
        .iter()
        .chain(graph.assertion_call_sites())
    {
        for projection in graph.forwarded_assertion_sites(caller) {
            if projection.table_members.is_none() {
                continue;
            }
            let helper = source(&projection.site);
            let Some(contracts) = by_helper.get(&helper) else {
                continue;
            };
            for contract in contracts {
                let matched = projection.site.alternatives().iter().any(|member| {
                    !member.has_unknown_target()
                        && member.targets().any(|candidate| {
                            candidate.node.is_none()
                                && contract.matches_member(&helper, candidate.target)
                        })
                });
                if matched {
                    edges.push((
                        source(caller),
                        contract.to.clone(),
                        EdgeKind::AssertionOwner,
                    ));
                }
            }
        }
    }
}
