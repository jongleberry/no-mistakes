fn edge_kind_for_import(import: &ExtractedImport) -> EdgeKind {
    import_kind_edge(import.kind)
}

include!("edge_import_reachability_policy.rs");
include!("edge_calls/liveness.rs");
include!("edge_import_reachability_traversal.rs");
include!("edge_import_reachability_reverse.rs");

pub(crate) fn compute_file_import_reachability(
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    needs_dep: bool,
    needs_eval: bool,
    needs_resource: bool,
) -> crate::codebase::ts_source::facts::ImportReachability {
    let mut reach = crate::codebase::ts_source::facts::ImportReachability::default();
    if needs_dep {
        reach.dependency = compute_reachable_function_scopes(facts, facts.raw_function_calls());
        reach.dynamic_import_reachers = dynamic_import_reachers(facts, facts.raw_function_calls());
        reach.callback_argument_scopes = facts
            .raw_function_calls()
            .iter()
            .filter(|call| {
                call.is_callback
                    && call.invocation
                        == crate::codebase::dependencies::extract::InvocationKind::Callback
                    && facts.callback_arguments.binary_search(&call.offset).is_ok()
                    && import_scope_is_reachable(
                        call.caller.as_deref(),
                        call.caller_id,
                        facts,
                        &reach.dependency,
                    )
            })
            .map(|call| crate::codebase::dependencies::extract::CallableId(call.offset))
            .collect();
    }
    if needs_eval {
        reach.evaluation = import_scopes_from_calls(facts, facts.raw_function_calls(), ImportRoots::Evaluation);
    }
    if needs_resource {
        reach.exported = import_scopes_from_calls(facts, facts.raw_function_calls(), ImportRoots::Exported);
        reach.resource = import_scopes_from_calls(facts, facts.raw_function_calls(), ImportRoots::Resource);
    }
    reach
}

fn reachable_function_scopes(
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
) -> HashSet<crate::codebase::dependencies::extract::CallableId> {
    if let Some(precomputed) = &facts.call_demand.import_reachability {
        return precomputed.dependency.clone();
    }
    if !facts.has_function_calls() || !facts.has_symbol_references() {
        return HashSet::new();
    }
    compute_reachable_function_scopes(facts, facts.function_calls())
}

fn compute_reachable_function_scopes(
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    calls: &[FunctionCall],
) -> HashSet<crate::codebase::dependencies::extract::CallableId> {
    let mut reachable = import_scopes_from_calls(facts, calls, ImportRoots::Dependency);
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
                    .get_or_init(|| import_scopes_from_calls(facts, calls, ImportRoots::Exported))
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
