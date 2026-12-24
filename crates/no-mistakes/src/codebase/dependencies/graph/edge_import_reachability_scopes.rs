/// Collect every canonical scope that can be a call target. Resource
/// diagnostics participate because a dynamic-only method still needs its
/// slash-separated scope (`api/load`) to resolve a dotted invocation
/// (`api.load()`) during reachability traversal.
fn known_function_scopes(
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
) -> HashSet<String> {
    let mut scopes: HashSet<String> = facts
        .imports
        .iter()
        .filter_map(|import| import.function_scope.clone())
        .collect();
    scopes.extend(
        facts
            .resource_calls
            .iter()
            .filter_map(|call| call.function_scope.clone()),
    );
    scopes.extend(
        facts
            .resource_diagnostics
            .iter()
            .filter_map(|diagnostic| diagnostic.function_scope.clone()),
    );
    scopes.extend(facts.exported_functions.iter().cloned());
    // Function declarations can be called before their body contributes an
    // import, resource, or nested call fact. Their canonical callable catalog
    // is the complete hoisted/local target set.
    scopes.extend(facts.callable_scopes.iter().cloned());
    scopes.extend(
        facts
            .function_calls
            .iter()
            .filter_map(|call| call.caller.clone()),
    );
    scopes
}

fn callable_id_for_scope(
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    index: &CallableFileIndex,
    scope: &str,
    binding_scope: Option<usize>,
) -> Option<crate::codebase::dependencies::extract::CallableId> {
    if let Some(id) = binding_scope.and_then(|scope_id| {
        let name = scope.rsplit('/').next().unwrap_or(scope);
        scoped_name(&index.callable_bindings, scope_id, name).copied()
    }) {
        return Some(id);
    }
    // Display scopes are intentionally non-unique. The caller identity drives
    // traversal; an unqualified target must be unambiguous before it can add a
    // reachability edge, rather than accidentally joining sibling declarations.
    let mut ids = facts
        .callable_scope_ids
        .iter()
        .filter_map(|(id, display)| (display == scope).then_some(*id));
    let first = ids.next()?;
    ids.next().is_none().then_some(first)
}

fn bare_module_node_in(interner: &PathInterner, specifier: &str) -> Option<NodeId> {
    if specifier.starts_with('.')
        || specifier.starts_with('/')
        || specifier.starts_with('#')
        || specifier.starts_with("node:")
    {
        return None;
    }
    Some(NodeId::module_in(interner, specifier))
}
