fn fallback_imported_symbols<'a>(
    include_all: bool,
    calls: &[crate::codebase::dependencies::extract::FunctionCall],
    refs: &[crate::codebase::dependencies::extract::FunctionCall],
    imported_symbols: &'a HashMap<String, ImportedSymbolTarget>,
    interner: &PathInterner,
) -> Vec<&'a ImportedSymbolTarget> {
    let mut imports = Vec::new();
    if include_all {
        // ⚡ Bolt: Cache the `target_node` key once per element so it runs exactly once each.
        // `sort_by_cached_key` caches keys for the sort, but `dedup_by_key` would recompute
        // them; pairing keys with targets up front avoids the redundant matching and `NodeId`
        // clones during dedup.
        let mut cached: Vec<_> = imported_symbols
            .values()
            .map(|target| (target_node(target, interner), target))
            .collect();
        cached.sort_by(|a, b| a.0.cmp(&b.0));
        cached.dedup_by(|a, b| a.0 == b.0);
        return cached.into_iter().map(|(_, target)| target).collect();
    }
    for call in calls
        .iter()
        .filter(|call| {
            call.target_identity
                == crate::codebase::dependencies::extract::CallTargetIdentity::ModuleExport
        })
        .chain(refs)
    {
        if call.caller.is_some() {
            continue;
        }
        if let Some(target) = imported_symbols.get(&call.callee) {
            imports.push(target);
        }
    }
    // ⚡ Bolt: Cache the `target_node` key once per element so it runs exactly once each,
    // avoiding the redundant calls `dedup_by_key` would make after the sort.
    let mut cached: Vec<_> = imports
        .into_iter()
        .map(|target| (target_node(target, interner), target))
        .collect();
    cached.sort_by(|a, b| a.0.cmp(&b.0));
    cached.dedup_by(|a, b| a.0 == b.0);
    cached.into_iter().map(|(_, target)| target).collect()
}

fn fallback_namespace_symbols(
    calls: &[crate::codebase::dependencies::extract::FunctionCall],
    refs: &[crate::codebase::dependencies::extract::FunctionCall],
    namespace_imports: &HashMap<String, ImportedSymbolTarget>,
    interner: &PathInterner,
) -> Vec<(NodeId, EdgeKind)> {
    let mut nodes = Vec::new();
    for call in calls
        .iter()
        .filter(|call| {
            call.target_identity
                == crate::codebase::dependencies::extract::CallTargetIdentity::ModuleExport
        })
        .chain(refs)
    {
        if call.caller.is_some() {
            continue;
        }
        let Some((namespace, member)) = call.callee.split_once('.') else {
            continue;
        };
        let Some(target) = namespace_imports.get(namespace) else {
            continue;
        };
        nodes.push(namespace_target_node(target, member, interner));
    }
    nodes.sort();
    nodes.dedup();
    nodes
}

// A runtime read with no matching binding visit is outside the symbol
// walk. Follow aliases backwards so their initializers also escape.
fn statement_reads<'a>(input: &ExportedValueEdgeInputs<'a>) -> FxHashSet<&'a str> {
    let refs = input.file_facts.symbol_references();
    let scoped: FxHashSet<_> = refs
        .iter()
        .filter(|r| r.caller.is_some())
        .map(|r| (r.offset, &r.callee))
        .collect();
    let objects = &input.file_facts.receiver_dispatch.objects;
    let mut pending: Vec<_> = refs
        .iter()
        .enumerate()
        .filter(|(index, r)| {
            r.caller.is_none()
                && !scoped.contains(&(r.offset, &r.callee))
                && objects.binary_search(index).is_err()
        })
        .map(|(_, r)| split_member(&r.callee).0)
        .collect();
    // Anonymous callbacks and IIFEs have call edges but no identifier read.
    let calls = input.file_facts.function_calls();
    pending.extend(
        calls
            .iter()
            .filter(|call| call.caller.is_none() && call.is_callback)
            .map(|call| call.callee.as_str()),
    );
    let mut reads = FxHashSet::default();
    while let Some(name) = pending.pop() {
        if !reads.insert(name) {
            continue;
        }
        for graph in [input.refs_by_caller, input.calls_by_caller] {
            if let Some(deps) = graph.get(name) {
                pending.extend(deps.iter().map(String::as_str));
            }
        }
    }
    reads
}

fn collect_top_level_imported_edges(
    input: &ExportedValueEdgeInputs<'_>,
    reached: &FxHashSet<&str>,
    edges: &mut Vec<Edge>,
) {
    use crate::codebase::dependencies::extract::CallTargetIdentity;
    let calls = input.file_facts.function_calls();
    let imported_calls = calls
        .iter()
        .filter(|call| call.target_identity == CallTargetIdentity::ModuleExport);
    if !imported_calls.clone().any(|call| call.caller.is_none()) {
        return;
    }
    let mut exports = exported_symbol_names(input.caller_to_export);
    exports.retain(|export| input.value_exports.contains(export));
    if exports.is_empty() {
        return;
    }
    // Every owner must be reached by the export walk and stay inside it.
    let reads = statement_reads(input);
    let mut owned = HashMap::new();
    for call in imported_calls.clone() {
        if let Some(owner) = &call.caller {
            let tracked = reached.contains(owner.as_str()) && !reads.contains(owner.as_str());
            *owned.entry((call.offset, &call.callee)).or_insert(true) &= tracked;
        }
    }
    let mut seen = FxHashSet::default();
    for call in imported_calls {
        if call.caller.is_some()
            || owned.get(&(call.offset, &call.callee)) == Some(&true)
            || !seen.insert(&call.callee)
        {
            continue;
        }
        let Some(imported) = input.imported_symbols.get(&call.callee) else {
            continue;
        };
        let (target, kind) = target_node(imported, input.interner);
        for export in &exports {
            edges.push((
                NodeId::symbol_in(input.interner, input.path, export.clone()),
                target.clone(),
                kind,
            ));
        }
    }
}

fn collect_file_scope_import_edges(
    path: &Path,
    caller_exports: &[String],
    value_exports: &HashSet<String>,
    imports: &[(NodeId, EdgeKind)],
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for export_symbol in caller_exports {
        if !value_exports.contains(export_symbol) {
            continue;
        }
        for (target, kind) in imports {
            edges.push((
                NodeId::symbol_in(interner, path, export_symbol.clone()),
                target.clone(),
                *kind,
            ));
        }
    }
}

fn exported_symbol_names(caller_to_export: &HashMap<String, Vec<String>>) -> Vec<String> {
    let mut exports: Vec<_> = caller_to_export
        .values()
        .flat_map(|exports| exports.iter().cloned())
        .collect();
    exports.sort();
    exports.dedup();
    exports
}
