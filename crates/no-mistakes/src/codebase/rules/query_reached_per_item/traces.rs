use crate::codebase::dependencies::graph::{DepGraph, NodeId, ResolvedCallSite};
use rayon::prelude::*;
use std::collections::BTreeMap;

#[cfg(not(test))]
macro_rules! legacy_reachable {
    ($($input:expr),*) => {};
}

#[cfg(test)]
#[macro_use]
#[path = "tests/legacy_traces.rs"]
mod legacy_traces;

pub(super) fn source_node(site: &ResolvedCallSite) -> NodeId {
    site.caller.as_deref().map_or_else(
        || NodeId::file(&site.file),
        |caller| {
            site.caller_id.map_or_else(
                || NodeId::symbol(&site.file, caller),
                |id| NodeId::callable(&site.file, caller.to_string(), id),
            )
        },
    )
}
pub(super) fn node_label(node: &NodeId) -> String {
    match node {
        NodeId::Symbol { symbol, .. } => symbol.to_string(),
        _ => "module".to_string(),
    }
}
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Reach {
    pub(super) path: Vec<String>,
    pub(super) transaction: bool,
}
pub(super) fn prefer_nontransaction(left: Reach, right: Reach) -> Reach {
    if left.transaction && !right.transaction {
        right
    } else {
        left
    }
}
pub(super) fn shortest(values: impl Iterator<Item = Reach>) -> Option<Reach> {
    values.min_by(|left, right| {
        (left.path.len(), &left.path, left.transaction).cmp(&(
            right.path.len(),
            &right.path,
            right.transaction,
        ))
    })
}

pub(super) type SinkMap<'a> = BTreeMap<NodeId, Vec<(&'a ResolvedCallSite, bool)>>;
pub(super) fn reachable(
    graph: &DepGraph,
    roots: &[NodeId],
    sinks: &SinkMap<'_>,
    excluded: &[NodeId],
) -> BTreeMap<NodeId, Option<Reach>> {
    legacy_reachable!(graph, roots, sinks, excluded);
    let sink_nodes = sinks.keys().collect::<crate::fx::FxHashSet<_>>();
    let excluded = excluded.iter().collect::<crate::fx::FxHashSet<_>>();
    roots
        .par_iter()
        .map(|node| {
            let mut paths = Vec::new();
            if sinks.contains_key(node) {
                paths.push((node.clone(), vec![node.clone()]));
            }
            paths.extend(
                graph
                    .call_traces_to_sinks_excluding(node, &sink_nodes, &excluded)
                    .into_iter()
                    .map(|trace| (trace.target, trace.nodes)),
            );
            let values = paths
                .into_iter()
                .flat_map(|(target, path)| {
                    sinks
                        .get(&target)
                        .into_iter()
                        .flatten()
                        .map(move |(site, transaction)| {
                            let mut labels = path.iter().map(node_label).collect::<Vec<_>>();
                            labels.push(site.source_callee.clone());
                            Reach {
                                path: labels,
                                transaction: *transaction,
                            }
                        })
                })
                .collect::<Vec<_>>();
            // Only-transaction classification examines all reached sinks,
            // not just whichever shortest trace happens to win a tie.
            let only_transaction =
                !values.is_empty() && values.iter().all(|value| value.transaction);
            let best = shortest(values.into_iter()).map(|mut value| {
                value.transaction = only_transaction;
                value
            });
            (node.clone(), best)
        })
        .collect()
}

pub(super) struct SiteFinding<'a> {
    pub file: String,
    pub line: u32,
    pub offset: u32,
    pub construct: &'a str,
    pub callee: &'a str,
    pub kind: &'a str,
    pub caller: Option<&'a str>,
    pub base_message: &'a str,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Pending {
    caller: u32,
    pub finding: super::RuleFinding,
    pub invocation: Option<u32>,
    pub downstream: Option<(String, usize)>,
}

impl Pending {
    pub(super) fn new(caller: u32, finding: super::RuleFinding) -> Self {
        Self {
            caller,
            finding,
            invocation: None,
            downstream: None,
        }
    }
}

pub(super) fn build_finding(meta: SiteFinding<'_>, reach: &Reach) -> Pending {
    let mut path = reach.path.clone();
    if let Some(caller) = meta.caller {
        path.insert(0, caller.to_string());
    }
    let path = path.join(" → ");
    let transaction = if reach.transaction {
        " (transaction client only; merge statements instead of parallelizing)"
    } else {
        ""
    };
    Pending::new(
        meta.offset,
        super::RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: super::RULE_ID.to_string(),
            file: meta.file,
            line: meta.line as usize,
            message: format!(
                "{}: {} `{}` reaches `{}` via {path}{transaction}",
                meta.base_message, meta.construct, meta.callee, meta.kind
            ),
            import: Some(meta.callee.to_string()),
            target: Some(format!("{}: {path}", meta.kind)),
        },
    )
}

/// Keep repeated physical calls on the same line distinct while deduplicating
/// an occurrence selected by overlapping rule applications.
pub(super) fn label_findings(findings: &mut Vec<Pending>) {
    findings.sort();
    findings.dedup();
    let mut totals = BTreeMap::new();
    for item in findings.iter() {
        *totals.entry(item.finding.clone()).or_insert(0usize) += 1;
    }
    let mut seen = BTreeMap::new();
    for item in findings {
        let finding = &mut item.finding;
        if totals.get(finding).copied().unwrap_or_default() > 1 {
            let occurrence = seen.entry(finding.clone()).or_insert(0usize);
            *occurrence += 1;
            finding.message = format!("{} (occurrence {})", finding.message, occurrence);
        }
    }
}
