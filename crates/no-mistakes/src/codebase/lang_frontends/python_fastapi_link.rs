fn record_fastapi_mount_handlers(
    facts: &mut LangFactMap,
    file: &Path,
    line: usize,
    source: &Path,
    raw_routes: &[&crate::codebase::lang_frontends::http_evidence::NativeRouteFact],
) {
    if let Some(owner) = facts.files.get_mut(file) {
        owner.mount_handlers.entry(line).or_default().extend(
            raw_routes
                .iter()
                .map(|route| (source.to_path_buf(), (*route).clone())),
        );
    }
}

fn fastapi_prefixes_for(
    node: &(PathBuf, String),
    names: &BTreeMap<PathBuf, Names>,
    incoming: &FastApiIncoming,
    unreadable: &FastApiUnreadable,
    seen: &mut BTreeSet<(PathBuf, String)>,
    gaps: &mut FastApiGaps,
) -> (BTreeSet<String>, bool) {
    use crate::codebase::lang_frontends::http_evidence::join_route_prefix;
    let mut keep_raw = unreadable.contains_key(node);
    let Some(edges) = incoming.get(node) else {
        return (BTreeSet::new(), keep_raw);
    };
    let Some(FastApiPrefix::Literal(own)) = names
        .get(&node.0)
        .and_then(|s| s.fastapi.routers.get(&node.1))
        .map(|i| &i.prefix)
    else {
        return (BTreeSet::new(), true);
    };
    let mut out = BTreeSet::new();
    for (parent_opt, include_prefix, diag_file, line) in edges {
        let local = join_route_prefix(include_prefix, own);
        let Some(parent) = parent_opt else {
            out.insert(local);
            continue;
        };
        if !seen.insert(parent.clone()) {
            keep_raw = true;
            gaps.push((
                diag_file.clone(),
                *line,
                "Cyclic FastAPI include_router mount; mounted route prefix cannot be determined."
                    .into(),
            ));
            continue;
        }
        let gaps_before = gaps.len();
        let (parent_prefixes, parent_keep_raw) =
            fastapi_prefixes_for(parent, names, incoming, unreadable, seen, gaps);
        seen.remove(parent);
        keep_raw |= parent_keep_raw;
        if parent_prefixes.is_empty() {
            if gaps.len() > gaps_before {
                continue;
            }
            match names
                .get(&parent.0)
                .and_then(|s| s.fastapi.routers.get(&parent.1))
                .map(|i| &i.prefix)
            {
                Some(FastApiPrefix::Literal(p)) if !p.is_empty() => {
                    out.insert(join_route_prefix(p, &local));
                }
                Some(FastApiPrefix::Unreadable(_)) => {
                    keep_raw = true;
                }
                _ => {
                    out.insert(local);
                }
            }
        } else {
            for outer in parent_prefixes {
                out.insert(join_route_prefix(&outer, &local));
            }
        }
    }
    (out, keep_raw)
}

fn link_fastapi_mounts(
    facts: &mut LangFactMap,
    names: &BTreeMap<PathBuf, Names>,
    modules: &Modules,
) {
    use crate::codebase::lang_frontends::http_evidence::{
        apply_mount_replacements, join_route_prefix, push_route_diagnostics, NativeRouteFact,
    };
    let active = names.values().any(|scope| {
        let f = &scope.fastapi;
        !f.includes.is_empty()
            || !f.unfollowed_passes.is_empty()
            || f.routers.values().any(|r| match &r.prefix {
                FastApiPrefix::Literal(p) => !p.is_empty(),
                FastApiPrefix::Unreadable(_) => true,
            })
    });
    if !active {
        return;
    }
    let (incoming, mut unreadable, mut gaps) = collect_fastapi_mounts(facts, names, modules);
    inherit_fastapi_unreadable(&incoming, &mut unreadable);
    for (source, scope) in names {
        let mut by_router: BTreeMap<_, Vec<&NativeRouteFact>> = BTreeMap::new();
        for (router, route) in &scope.fastapi.local_routes {
            by_router
                .entry((source.clone(), router.clone()))
                .or_default()
                .push(route);
        }
        // link_routes already verified the decorator. Keep its file as the
        // handler location while using the provider's router for mounts.
        for (receiver, route) in &scope.imported_routes {
            let reference = FastApiRouterRef::Qualified(receiver.receiver.clone());
            if let Some(node) = resolve_fastapi_ref(facts, names, modules, source, &reference) {
                if facts
                    .files
                    .get(source)
                    .is_some_and(|file| file.routes.contains(route))
                {
                    by_router.entry(node).or_default().push(route);
                }
            }
        }
        let mut replacements = Vec::new();
        for (node, raw_routes) in by_router {
            for (file, line) in unreadable.get(&node).into_iter().flatten() {
                record_fastapi_mount_handlers(facts, file, *line, source, &raw_routes);
            }
            let mut seen = BTreeSet::from([node.clone()]);
            let gaps_before = gaps.len();
            let (prefixes, keep_raw) =
                fastapi_prefixes_for(&node, names, &incoming, &unreadable, &mut seen, &mut gaps);
            let cycle_sites: BTreeSet<_> = gaps[gaps_before..]
                .iter()
                .map(|(file, line, _)| (file.clone(), *line))
                .collect();
            for (file, line) in cycle_sites {
                record_fastapi_mount_handlers(facts, &file, line, source, &raw_routes);
            }
            if prefixes.is_empty() {
                continue;
            }
            for raw in raw_routes {
                let mut mounted: Vec<_> = prefixes
                    .iter()
                    .map(|p| NativeRouteFact {
                        path: join_route_prefix(p, &raw.path),
                        ..raw.clone()
                    })
                    .collect();
                if keep_raw {
                    mounted.push(raw.clone());
                }
                replacements.push((raw.clone(), mounted));
            }
        }
        if let Some(file) = facts.files.get_mut(source) {
            apply_mount_replacements(file, replacements);
        }
    }
    push_route_diagnostics(facts, gaps);
}
