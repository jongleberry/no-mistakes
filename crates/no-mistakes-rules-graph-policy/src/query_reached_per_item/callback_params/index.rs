use super::super::{CheckFactMap, DepGraph};
use super::eager::push_eager_edge;
use super::{node_callable_key, usable_ts, PerItemParamIndex};
use no_mistakes_core::codebase::dependencies::extract::{CallableId, InvocationKind, ValueCall};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::fx::FxHashMap;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod files;
#[cfg(test)]
mod tests;

pub(super) type FileParamTargets =
    BTreeMap<PathBuf, FxHashMap<(usize, String), (CallableId, usize)>>;
pub(super) type EagerEdge = (CallableId, Option<(u32, String)>);
pub(super) type FileEagerParents = BTreeMap<PathBuf, FxHashMap<CallableId, Vec<EagerEdge>>>;

impl PerItemParamIndex {
    pub(super) fn call_at<'a>(
        &self,
        file: &Path,
        ts: &'a TsFileFacts,
        offset: u32,
        source_callee: &str,
    ) -> Option<&'a ValueCall> {
        let index = self
            .file_call_indices
            .get(file)?
            .get(&(offset, source_callee.to_owned()))?;
        ts.value_flow.calls.get(*index).map(std::sync::Arc::as_ref)
    }

    pub(in super::super) fn build(
        root: &Path,
        config: &no_mistakes_core::config::v2::NoMistakesConfig,
        graph: &DepGraph,
        facts: &CheckFactMap,
        session: Option<&no_mistakes_core::codebase::analysis_session::AnalysisSession>,
    ) -> Self {
        // Caller ordinals are global. Per-file analysis needs only the immutable
        // graph and facts, so neither branch waits for the other's indexes.
        let ((callers_by_target, mut file_eager), batches) = rayon::join(
            || index_callers(graph, facts),
            || files::collect(graph, facts),
        );
        let mut positions = super::positions::Positions::default();
        let mut direct = BTreeMap::new();
        let mut file_params = BTreeMap::new();
        let mut param_defaults = BTreeMap::new();
        let mut file_call_indices = BTreeMap::new();
        for batch in batches {
            positions.extend(batch.positions);
            direct.extend(batch.direct);
            file_params.extend(batch.params);
            param_defaults.extend(batch.defaults);
            file_call_indices.extend(batch.calls);
            // Resolved edges precede iterator edges even when the latter
            // finished first. Preserve deduplication at their boundary.
            for (file, methods) in batch.eager {
                let entry = file_eager.entry(file).or_default();
                for (child, edges) in methods {
                    for edge in edges {
                        push_eager_edge(entry, child, edge);
                    }
                }
            }
        }
        // Emit direct sites in path order regardless of file-universe order.
        let direct_params = direct.into_values().flatten().collect();
        Self {
            positions,
            direct_params,
            file_params,
            param_defaults,
            callers_by_target,
            file_call_indices,
            promise_overrides: super::promise_init::PromiseOverrideIndex::build(
                root, config, graph, facts, session,
            ),
            file_eager,
            mutated_exports: super::resolve_member::collect_mutated_exports(graph, facts),
        }
    }
}

fn index_callers(
    graph: &DepGraph,
    facts: &CheckFactMap,
) -> (super::CallersByTarget, FileEagerParents) {
    let mut file_eager: FileEagerParents = BTreeMap::new();
    let mut callers_by_target = super::CallersByTarget::new();
    for (ordinal, site) in graph.resolved_call_sites().iter().enumerate() {
        for target in site.target_nodes() {
            let Some(key) = node_callable_key(facts, target) else {
                continue;
            };
            if site.invocation == InvocationKind::Call && key.0.as_path() == site.file.as_ref() {
                if let Some(caller) = site.caller_id.filter(|caller| *caller != key.1) {
                    let is_gen = usable_ts(facts, &site.file)
                        .is_some_and(|ts| ts.value_flow.generator_callables.contains(&key.1));
                    if !is_gen {
                        let edge = Some((site.offset, site.source_callee.to_string()));
                        push_eager_edge(
                            file_eager.entry(site.file.to_path_buf()).or_default(),
                            key.1,
                            (caller, edge),
                        );
                    }
                }
            }
            callers_by_target.entry(key).or_default().push(ordinal);
        }
    }
    (callers_by_target, file_eager)
}
