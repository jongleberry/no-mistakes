use no_mistakes_core::codebase::dependencies::extract::ImportKind;
use std::path::PathBuf;

#[derive(Clone, PartialEq, Eq)]
pub(super) struct ResolvedLoader {
    pub(super) file: PathBuf,
    pub(super) local: Option<String>,
}

pub(super) fn loader_relevant(
    shared: &no_mistakes_core::codebase::check_facts::CheckFactMap,
    loader: &ResolvedLoader,
) -> bool {
    let Some(local) = &loader.local else {
        return true;
    };
    let Some(facts) = shared.ts.get(&loader.file) else {
        return true;
    };
    let facts = &facts.ts;
    if !facts
        .imports
        .iter()
        .any(|import| import.kind == ImportKind::Dynamic)
    {
        return false;
    }
    if facts.imports.iter().any(|import| {
        import.kind == ImportKind::Dynamic && import.function_scope_id.is_none()
    }) {
        return true;
    }
    let computed;
    let reachers = if let Some(reachability) = facts.call_demand.import_reachability.as_ref() {
        &reachability.dynamic_import_reachers
    } else if facts.has_function_calls() {
        computed = no_mistakes_core::codebase::dependencies::graph::dynamic_import_reachers(
            facts,
            facts.raw_function_calls(),
        );
        &computed
    } else {
        return true;
    };
    let mut ids = facts
        .callable_bindings
        .iter()
        .filter(|(scope, name, _)| *scope == 0 && name == local)
        .map(|(_, _, id)| *id);
    let Some(first) = ids.next() else {
        return true;
    };
    std::iter::once(first)
        .chain(ids)
        .any(|id| reachers.contains(&id))
}
