use super::exact_local_callable;
use super::index::{EagerEdge, FileEagerParents};
use crate::codebase::dependencies::extract::{CallableId, ValueExpression};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::fx::FxHashMap;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const EAGER_ITERATORS: &[&str] = &[
    "map", "flatMap", "forEach", "filter", "some", "every", "reduce", "find",
];

pub(super) fn push_eager_edge(
    map: &mut FxHashMap<CallableId, Vec<EagerEdge>>,
    child: CallableId,
    edge: EagerEdge,
) {
    let parents = map.entry(child).or_default();
    if !parents.contains(&edge) {
        parents.push(edge);
    }
}

pub(super) fn build_eager_parents(
    file: &Path,
    ts: &TsFileFacts,
    resolved_custom_methods: &BTreeSet<(PathBuf, u32, String)>,
) -> FxHashMap<CallableId, Vec<EagerEdge>> {
    let mut map: FxHashMap<CallableId, Vec<EagerEdge>> = FxHashMap::default();
    for call in &ts.value_flow.calls {
        let Some(parent) = call.context else { continue };
        let Some((_, method)) = call.source_callee.rsplit_once('.') else {
            continue;
        };
        if !EAGER_ITERATORS.contains(&method)
            || resolved_custom_methods.contains(&(
                file.to_path_buf(),
                call.offset,
                call.source_callee.clone(),
            ))
        {
            continue;
        }
        let cb_id = match call.arguments.first() {
            Some(ValueExpression::Callable(id)) => Some(*id),
            Some(ValueExpression::Named {
                name,
                scope: Some(scope),
                ..
            }) => exact_local_callable(ts, name, *scope),
            _ => None,
        };
        if let Some(cb_id) = cb_id.filter(|id| !ts.value_flow.generator_callables.contains(id)) {
            let edge = Some((call.offset, call.source_callee.clone()));
            push_eager_edge(&mut map, cb_id, (parent, edge));
        }
    }
    map
}

pub(super) fn merge_file_eager(
    file_eager: &mut FileEagerParents,
    file: &Path,
    ts: &TsFileFacts,
    resolved_custom_methods: &BTreeSet<(PathBuf, u32, String)>,
) {
    let eager = build_eager_parents(file, ts, resolved_custom_methods);
    if eager.is_empty() {
        return;
    }
    let entry = file_eager.entry(file.to_path_buf()).or_default();
    for (child, edges) in eager {
        for edge in edges {
            push_eager_edge(entry, child, edge);
        }
    }
}
