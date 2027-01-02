fn local_scope_names(
    calls_by_caller: &HashMap<String, Vec<String>>,
    refs_by_caller: &HashMap<String, Vec<String>>,
    scoped_imports: &HashMap<String, Vec<(NodeId, EdgeKind)>>,
) -> HashSet<String> {
    calls_by_caller
        .keys()
        .chain(refs_by_caller.keys())
        .chain(scoped_imports.keys())
        .cloned()
        .collect()
}

fn exported_local_is_callable(
    symbols: &crate::codebase::ts_symbols::FileSymbols,
    exported_functions: &[String],
    local: &str,
) -> bool {
    symbols.exports.iter().any(|export| {
        let local_name = export_local_name(export);
        (local_name == local && matches!(export.kind, ExportKind::Function | ExportKind::Class))
            || (local_name == local
                && exported_functions.iter().any(|name| name == local)
                && matches!(
                    export.kind,
                    ExportKind::Const | ExportKind::Let | ExportKind::Var | ExportKind::Default
                ))
    })
}

fn resolve_local_scope(
    caller: &str,
    target_function: &str,
    scopes: &HashSet<String>,
) -> Option<String> {
    if scopes.contains(target_function) {
        return Some(target_function.to_string());
    }
    nested_local_scope(caller, target_function, scopes)
}

fn nested_local_scope(
    caller: &str,
    target_function: &str,
    scopes: &HashSet<String>,
) -> Option<String> {
    let mut scope = caller;
    loop {
        let candidate = format!("{scope}/{target_function}");
        if scopes.contains(&candidate) {
            return Some(candidate);
        }
        let (parent, _) = scope.rsplit_once('/')?;
        scope = parent;
    }
}

// Only a complete statement walk can disprove an escape. Unlike the export
// walk, this must keep possible callers when a local target is unknown.
fn statement_reads_resolved(input: &ExportedValueEdgeInputs<'_>) -> bool {
    use crate::codebase::dependencies::extract::CallTargetIdentity;
    let mut pending = Vec::new();
    let dispatch = &input.file_facts.receiver_dispatch;
    for (records, ignored) in [
        (input.file_facts.symbol_references(), dispatch.objects.as_slice()),
        (input.file_facts.function_calls(), &[][..]),
    ] {
        let scoped: FxHashSet<_> = records
            .iter()
            .filter(|r| r.caller.is_some())
            .map(|r| (r.offset, &r.callee))
            .collect();
        for (index, record) in records.iter().enumerate() {
            if let Some(caller) = &record.caller {
                // The binding walk owns the call that produced a result. Also
                // follow local values consumed at load time, without treating
                // the imported producer itself as an unresolved statement.
                if record.caller_id.is_some_and(|id| dispatch.eager_initializers.contains(&id)) {
                    let head = record.callee.split('.').next().unwrap_or_default();
                    if let Some(scope) = resolve_local_scope(caller, head, input.local_scopes) {
                        pending.push(scope);
                    } else if record.is_callback {
                        return false;
                    }
                }
                continue;
            }
            if record.offset != 0 && scoped.contains(&(record.offset, &record.callee)) {
                continue;
            }
            // An export clause or the head of a longer reference isn't a separate read.
            if ignored.binary_search(&index).is_ok() {
                continue;
            }
            let Some(scope) = resolve_local_scope("", &record.callee, input.local_scopes) else {
                return false;
            };
            pending.push(scope);
        }
    }
    let mut reads = FxHashSet::default();
    while let Some(caller) = pending.pop() {
        if !reads.insert(caller.clone()) {
            continue;
        }
        let refs = input.refs_by_caller.get(&caller).into_iter().flatten();
        // Include unresolved calls too. The resolved graph omits them.
        let calls = input
            .call_records_by_caller
            .get(&caller)
            .into_iter()
            .flatten();
        // A local helper can share the imported name. The resolved import
        // identity still proves this walk has reached a producer.
        if calls.clone().any(|call| call.target_identity == CallTargetIdentity::ModuleExport) {
            return false;
        }
        for name in refs.chain(calls.map(|call| &call.callee)) {
            let Some(scope) = resolve_local_scope(&caller, name, input.local_scopes) else {
                return false;
            };
            // A module binding can hide a same-named nested helper in the
            // bare-name lookup. Neither binding alone proves non-use.
            if scope == *name && nested_local_scope(&caller, name, input.local_scopes).is_some() {
                return false;
            }
            pending.push(scope);
        }
    }
    true
}
