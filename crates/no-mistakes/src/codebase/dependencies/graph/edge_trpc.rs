fn collect_trpc_edges(
    root: &Path,
    graph_files: &GraphFiles,
    resolver: &dyn Fn(&str, &Path) -> Option<PathBuf>,
    facts: Option<&dyn TsFactLookup>,
    config_options: Option<&GraphConfigOptions>,
    interner: &PathInterner,
) -> Vec<Edge> {
    let Some(options) = config_options else {
        return Vec::new();
    };
    if options.trpc_routers.is_empty() {
        return Vec::new();
    }
    let Some(globset) = compile_trpc_router_globset(&options.trpc_routers) else {
        return Vec::new();
    };
    let Some(facts) = facts else {
        return Vec::new();
    };
    let mut procedures: HashMap<String, PathBuf> = HashMap::new();
    for path in graph_files.indexable() {
        let rel = path.strip_prefix(root).unwrap_or(path);
        if !globset.is_match(rel) {
            continue;
        }
        let Some(file_facts) = facts.get_ts_facts(path) else {
            continue;
        };
        for shape in &file_facts.trpc_procedures.roots {
            expand_router(path, shape, facts, resolver, &mut procedures);
        }
    }
    let mut edges = Vec::new();
    for path in graph_files.indexable() {
        let Some(file_facts) = facts.get_ts_facts(path) else {
            continue;
        };
        for call in &file_facts.trpc_calls {
            if let Some(receiver) = &call.receiver {
                if !router_binding(path, receiver.clone(), facts, resolver).is_some_and(
                    |(file, name)| {
                        facts
                            .get_ts_facts(&file)
                            .is_some_and(|module| module.trpc_procedures.clients.contains(&name))
                    },
                ) {
                    continue;
                }
            }
            let Some(router_file) = procedures.get(&call.path) else {
                continue;
            };
            let procedure = NodeId::trpc_procedure_in(interner, router_file, call.path.clone());
            edges.push((
                NodeId::file_in(interner, path),
                procedure.clone(),
                EdgeKind::TrpcCall,
            ));
            edges.push((
                procedure,
                NodeId::file_in(interner, router_file),
                EdgeKind::TrpcProcedure,
            ));
        }
    }
    edges.sort_by(|left, right| {
        (
            left.0.display_name(root),
            left.1.display_name(root),
            left.2.sort_key(),
        )
            .cmp(&(
                right.0.display_name(root),
                right.1.display_name(root),
                right.2.sort_key(),
            ))
    });
    edges.dedup();
    edges
}

fn collect_trpc_edges_for_plan(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    resolver: &dyn ImportResolution,
) -> Vec<Edge> {
    if !edge_inputs.plan.trpc {
        return Vec::new();
    }
    crate::perf_trace::trace("graph.trpc", || {
        collect_trpc_edges(
            edge_inputs.root,
            edge_inputs.graph_files,
            &|source, file| resolver.resolve(source, file),
            facts,
            edge_inputs.config_options,
            &edge_inputs.interner,
        )
    })
}

// Track active bindings, not just files. A shared router can be mounted twice.
fn expand_router(
    path: &Path,
    shape: &crate::codebase::ts_trpc::router::RouterShape,
    facts: &dyn TsFactLookup,
    resolver: &dyn Fn(&str, &Path) -> Option<PathBuf>,
    procedures: &mut HashMap<String, PathBuf>,
) {
    let active = shape
        .owner
        .iter()
        .map(|name| (path.to_owned(), name.clone()))
        .collect::<Vec<_>>();
    let mut pending = vec![(path.to_owned(), shape.clone(), String::new(), active)];
    while let Some((file, shape, prefix, active)) = pending.pop() {
        for procedure in shape.procedures {
            procedures
                .entry(format!("{prefix}{procedure}"))
                .or_insert_with(|| file.clone());
        }
        for (mount, local) in shape.references {
            let Some((target, name)) = router_binding(&file, local, facts, resolver) else {
                continue;
            };
            let key = (target, name);
            if active.contains(&key) {
                continue;
            }
            let Some(module) = facts.get_ts_facts(&key.0) else {
                continue;
            };
            let Some(child) = module.trpc_procedures.bindings.get(&key.1) else {
                continue;
            };
            let mut branch = active.clone();
            branch.push(key.clone());
            let next = if mount.is_empty() {
                prefix.clone()
            } else {
                format!("{prefix}{mount}.")
            };
            pending.push((key.0, child.clone(), next, branch));
        }
    }
}

fn router_binding(
    file: &Path,
    mut local: String,
    facts: &dyn TsFactLookup,
    resolver: &dyn Fn(&str, &Path) -> Option<PathBuf>,
) -> Option<(PathBuf, String)> {
    let mut file = file.to_owned();
    let mut seen = std::collections::HashSet::new();
    let mut exported = false;
    while seen.insert((file.clone(), local.clone(), exported)) {
        let module = facts.get_ts_facts(&file)?;
        if exported {
            let binding = module
                .exported_bindings
                .iter()
                .find(|b| b.exported == local)?;
            local = binding.local.clone();
            if let Some(source) = &binding.specifier {
                file = resolver(source, &file)?;
                continue;
            }
        }
        if let Some(target) = module.trpc_procedures.aliases.get(&local) {
            local = target.clone();
            exported = false;
            continue;
        }
        if module.trpc_procedures.bindings.contains_key(&local)
            || module.trpc_procedures.clients.contains(&local)
        {
            return Some((file, local));
        }
        let binding = module
            .imported_bindings
            .iter()
            .find(|b| !b.is_type_only && b.local == local)?;
        file = resolver(&binding.specifier, &file)?;
        local = binding.imported.clone();
        exported = true;
    }
    None
}
