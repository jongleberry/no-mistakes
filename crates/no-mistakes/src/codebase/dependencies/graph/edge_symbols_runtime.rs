struct SymbolRuntimeEdgeInputs<'a> {
    path: &'a Path,
    caller_exports: &'a [String],
    caller: &'a str,
    calls_by_caller: &'a HashMap<String, Vec<FunctionCall>>,
    http_route_defs: &'a [RouteDef],
    process_spawns: &'a [crate::codebase::ts_process_spawn::SpawnEdge],
    visible_files: &'a dyn crate::codebase::ts_resolver::VisiblePathLookup,
    interner: &'a PathInterner,
}

fn collect_symbol_runtime_owner_file_edges(
    inputs: SymbolRuntimeEdgeInputs<'_>,
    edges: &mut Vec<Edge>,
) {
    let interner = inputs.interner;
    if inputs.http_route_defs.is_empty() && inputs.process_spawns.is_empty() {
        return;
    }
    let Some(calls) = inputs.calls_by_caller.get(inputs.caller) else {
        return;
    };
    let process_targets =
        symbol_process_targets(calls, inputs.process_spawns, inputs.visible_files);
    let http_targets = symbol_http_targets(inputs.path, calls, inputs.http_route_defs);
    if http_targets.is_empty() && process_targets.is_empty() {
        return;
    }
    for caller_export in inputs.caller_exports {
        let from = NodeId::symbol_in(interner, inputs.path, caller_export.clone());
        for target in &http_targets {
            edges.push((
                from.clone(),
                NodeId::file_in(interner, target.clone()),
                EdgeKind::HttpCall,
            ));
        }
        for target in &process_targets {
            edges.push((
                from.clone(),
                NodeId::file_in(interner, target.clone()),
                EdgeKind::ProcessSpawn,
            ));
        }
    }
}

/// The entries launched by the caller's own calls. The spawn extractor alone
/// decides what a launch is; a call owns the edges that start at its offset.
fn symbol_process_targets(
    calls: &[FunctionCall],
    process_spawns: &[crate::codebase::ts_process_spawn::SpawnEdge],
    visible_files: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
) -> Vec<PathBuf> {
    let offsets: crate::fx::FxHashSet<u32> = calls.iter().map(|call| call.offset).collect();
    let mut targets: Vec<PathBuf> = process_spawns
        .iter()
        .filter(|spawn| {
            spawn.offset.is_some_and(|offset| offsets.contains(&offset))
                && visible_files.contains_visible(&spawn.entry)
        })
        .map(|spawn| spawn.entry.clone())
        .collect();
    targets.sort();
    targets.dedup();
    targets
}

fn symbol_http_targets(
    path: &Path,
    calls: &[FunctionCall],
    route_defs: &[RouteDef],
) -> Vec<PathBuf> {
    use crate::codebase::lang_frontends::call_method_matches_route;

    let mut targets = Vec::new();
    for call in calls {
        if !is_http_callee(&call.callee) {
            continue;
        }
        let Some(static_arg) = call.static_arg.as_deref() else {
            continue;
        };
        let call_method = dotted_callee_parts(&call.callee)
            .map(|(_, method)| method.to_ascii_uppercase());
        let (explicit_head, matched) =
            route_def_matches_call(route_defs, static_arg, call_method.as_deref(), false);
        for idx in matched {
            let def = &route_defs[idx];
            if def.file != path
                && call_method_matches_route(
                    call_method.as_deref(),
                    &def.method,
                    def.implicit_head,
                    explicit_head,
                )
            {
                targets.push(def.file.clone());
            }
        }
    }
    targets.sort();
    targets.dedup();
    targets
}

fn is_http_callee(callee: &str) -> bool {
    const METHODS: &[&str] = &["delete", "get", "head", "options", "patch", "post", "put"];
    callee == "fetch"
        || dotted_callee_parts(callee).is_some_and(|(_, method)| METHODS.contains(&method))
}

fn dotted_callee_parts(callee: &str) -> Option<(&str, &str)> {
    callee.rsplit_once('.')
}
