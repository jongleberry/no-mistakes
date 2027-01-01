use super::{NodeId, TsFactLookup};
use crate::codebase::analysis_session::PathInterner;
use crate::fx::{fx_map, FxHashMap};
use std::path::PathBuf;
use std::sync::Arc;

pub(super) fn file_callable_nodes(
    files: &[PathBuf],
    facts: Option<&dyn TsFactLookup>,
    interner: &Arc<PathInterner>,
) -> Vec<NodeId> {
    files
        .iter()
        .flat_map(|path| {
            facts
                .and_then(|facts| facts.get_ts_facts(path))
                .into_iter()
                .flat_map({
                    let interner = Arc::clone(interner);
                    move |file| {
                        let interner = Arc::clone(&interner);
                        let mut ids_by_scope: FxHashMap<&str, Vec<_>> = fx_map();
                        for (id, scope) in &file.callable_scope_ids {
                            ids_by_scope.entry(scope.as_str()).or_default().push(*id);
                        }
                        file.callable_scopes.iter().flat_map(move |scope| {
                            match ids_by_scope.get(scope.as_str()).map(Vec::as_slice) {
                                None | Some([]) => vec![NodeId::symbol_in(&interner, path, scope)],
                                Some(ids) => ids
                                    .iter()
                                    .map(|id| NodeId::callable_in(&interner, path, scope, *id))
                                    .collect(),
                            }
                        })
                    }
                })
        })
        .collect()
}
