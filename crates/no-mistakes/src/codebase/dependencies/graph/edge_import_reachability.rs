include!("edge_import_reachability_policy.rs");
include!("edge_calls/liveness.rs");
include!("edge_import_reachability_traversal.rs");

fn reachable_function_scopes(
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
) -> HashSet<crate::codebase::dependencies::extract::CallableId> {
    let mut reachable = import_scopes(facts, ImportRoots::Dependency);
    // A private constructor may run through an exported factory. Preserve
    // its field loads without promoting the factory to module execution.
    let exported = std::cell::OnceCell::new();
    for &index in &facts.instance_field_imports {
        let import = &facts.imports[index];
        if !matches!(import.kind, ImportKind::Require | ImportKind::Dynamic) {
            continue;
        }
        if let Some(id) = import.function_scope_id {
            if !reachable.contains(&id)
                && exported
                    .get_or_init(|| import_scopes(facts, ImportRoots::Exported))
                    .contains(&id)
            {
                reachable.insert(id);
            }
        }
    }
    reachable
}

#[derive(Clone, Copy, PartialEq)]
enum ImportRoots {
    Dependency,
    Evaluation,
    Exported,
    /// `Exported`, plus anonymous closures at module level.
    Resource,
}
