use super::super::config::{exempt, Sinks};
use super::super::traces::source_node;
use super::super::{CheckFactMap, DepGraph, NodeId};
use super::forward::{incomplete_params, propagate_transitive, PropagateCtx};
use super::index::EagerEdge;
use super::page_reads;
use super::{EffectParamIndex, PerItemParamIndex, ProofParams};
use no_mistakes_core::codebase::dependencies::extract::CallableId;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

impl PerItemParamIndex {
    pub(in super::super) fn has_any(&self) -> bool {
        !self.direct_params.is_empty()
    }

    pub(in super::super) fn for_effect<'a>(
        &'a self,
        graph: &'a DepGraph,
        facts: &CheckFactMap,
        sinks: &Sinks<'_>,
        other_sinks: &[Sinks<'_>],
        excluded: &[NodeId],
        exempt_capped_cursor_page_reads: bool,
    ) -> EffectParamIndex<'a> {
        let effect = sinks.effect();
        let excluded_sites: BTreeSet<(PathBuf, u32, String)> = graph
            .resolved_call_sites()
            .iter()
            .filter(|site| {
                exempt(effect, &site.source_callee)
                    || excluded.binary_search(&source_node(site)).is_ok()
                    || (!site.targets().is_empty()
                        && site.targets().all(|candidate| {
                            candidate
                                .node
                                .is_some_and(|node| excluded.binary_search(node).is_ok())
                        }))
            })
            .map(|site| {
                (
                    site.file.to_path_buf(),
                    site.offset,
                    site.source_callee.to_string(),
                )
            })
            .collect();
        let mut proven_sites: FxHashMap<(PathBuf, u32, String), bool> = FxHashMap::default();
        let mut other_proven_sites: FxHashMap<(PathBuf, u32, String), bool> = FxHashMap::default();
        for site in graph.resolved_call_sites() {
            let key = (
                site.file.to_path_buf(),
                site.offset,
                site.source_callee.to_string(),
            );
            if let Some(transaction) = sinks.match_proven_site(site) {
                proven_sites
                    .entry(key.clone())
                    .and_modify(|existing| *existing = *existing && transaction)
                    .or_insert(transaction);
            } else {
                for other in other_sinks {
                    if let Some(transaction) = other.match_proven_site(site) {
                        other_proven_sites
                            .entry(key.clone())
                            .and_modify(|existing| *existing = *existing && transaction)
                            .or_insert(transaction);
                    }
                }
            }
        }
        let mut params = super::ParamIndices::new();
        let mut param_call_sites: BTreeMap<(PathBuf, u32, String), CallableId> = BTreeMap::new();
        let mut proofs = ProofParams::default();
        for (id, site) in self.direct_params.iter().enumerate() {
            let key = (site.file.clone(), site.offset, site.callee.clone());
            if exempt(effect, &site.callee)
                || page_reads::exempts(exempt_capped_cursor_page_reads, site)
                || excluded_sites.contains(&key)
                || site.iter_site.as_ref().is_some_and(|(off, callee)| {
                    excluded_sites.contains(&(site.file.clone(), *off, callee.clone()))
                })
            {
                continue;
            }
            if repetition_within(
                &site.file,
                site.caller_id,
                site.owner,
                self.file_eager.get(&site.file),
                &excluded_sites,
                None,
            )
            .is_none()
            {
                continue;
            }
            params
                .entry((site.file.clone(), site.owner))
                .or_default()
                .entry(site.param_idx)
                .or_default()
                .insert(
                    super::Route {
                        origin: Some(id),
                        repeated: false,
                    },
                    Vec::new(),
                );
            let proof_key = (site.file.clone(), site.owner, site.param_idx);
            if let Some(transaction) = proven_sites.get(&key).copied() {
                proofs
                    .current
                    .entry(proof_key)
                    .and_modify(|(_, existing)| *existing = *existing && transaction)
                    .or_insert_with(|| (site.callee.clone(), transaction));
            } else if other_proven_sites.contains_key(&key) {
                proofs.foreign.insert(proof_key);
            }
            param_call_sites.insert(key, site.owner);
        }
        let repetition = super::repetition::Repetition::build(
            graph,
            facts,
            &self.positions,
            &excluded_sites,
            exempt_capped_cursor_page_reads,
        );
        let ctx = PropagateCtx {
            repetition: &repetition,
            graph,
            callers_by_target: &self.callers_by_target,
            facts,
            file_params: &self.file_params,
            file_calls: &self.file_call_indices,
            file_eager: &self.file_eager,
            excluded_sites: &excluded_sites,
            excluded,
        };
        propagate_transitive(&ctx, &mut params, &mut proofs);
        let incomplete_params = incomplete_params(&ctx);
        EffectParamIndex {
            sites: graph.resolved_call_sites(),
            repetition,
            shared: self,
            params,
            incomplete_params,
            param_call_sites,
            proven_params: proofs.current,
            foreign_proven_params: proofs.foreign,
        }
    }
}

// Stop at the parameter owner. Other invocations of that shared helper
// must not turn a one-shot caller into a repeated one.
pub(super) fn repetition_within(
    file: &Path,
    caller_id: Option<CallableId>,
    owner: CallableId,
    eager_parents: Option<&FxHashMap<CallableId, Vec<EagerEdge>>>,
    excluded_sites: &BTreeSet<(PathBuf, u32, String)>,
    roots: Option<&FxHashSet<CallableId>>,
) -> Option<bool> {
    let mut stack = vec![(caller_id?, false)];
    let mut found = None;
    let mut visited = FxHashSet::default();
    while let Some((current, repeated)) = stack.pop() {
        if current == owner {
            if repeated || roots.is_none() {
                return Some(repeated);
            }
            found = Some(false);
            continue;
        }
        let repeated = repeated || roots.is_some_and(|ids| ids.contains(&current));
        if !visited.insert((current, repeated)) {
            continue;
        }
        if let Some(parents) = eager_parents.and_then(|map| map.get(&current)) {
            for (parent, site_opt) in parents {
                if let Some((offset, callee)) = site_opt {
                    if excluded_sites.contains(&(file.to_path_buf(), *offset, callee.clone())) {
                        continue;
                    }
                }
                stack.push((*parent, repeated));
            }
        }
    }
    found
}
