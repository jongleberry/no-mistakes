type FastApiEdge = (Option<(PathBuf, String)>, String, PathBuf, usize);
type FastApiIncoming = BTreeMap<(PathBuf, String), Vec<FastApiEdge>>;
type FastApiGaps = Vec<(PathBuf, usize, String)>;

fn resolve_fastapi_ref(
    facts: &LangFactMap,
    names: &BTreeMap<PathBuf, Names>,
    modules: &Modules,
    source: &Path,
    target: &FastApiRouterRef,
) -> Option<(PathBuf, String)> {
    match target {
        FastApiRouterRef::Local(name) => Some((source.to_path_buf(), name.clone())),
        FastApiRouterRef::Qualified(q) => {
            let (module, object) = q.rsplit_once('.')?;
            let provider = imported_file(facts, modules, names, source, module)?;
            let (owner, visible) = visible_provider(modules, names, provider, object)?;
            visible
                .fastapi
                .routers
                .contains_key(object)
                .then(|| (owner.to_path_buf(), object.to_owned()))
        }
        FastApiRouterRef::Unresolvable => None,
    }
}

fn fastapi_prefixes_for(
    node: &(PathBuf, String),
    names: &BTreeMap<PathBuf, Names>,
    incoming: &BTreeMap<(PathBuf, String), Vec<FastApiEdge>>,
    seen: &mut BTreeSet<(PathBuf, String)>,
    gaps: &mut Vec<(PathBuf, usize, String)>,
) -> BTreeSet<String> {
    use crate::codebase::lang_frontends::http_evidence::join_route_prefix;
    let Some(edges) = incoming.get(node) else {
        return BTreeSet::new();
    };
    let Some(FastApiPrefix::Literal(own)) = names
        .get(&node.0)
        .and_then(|s| s.fastapi.routers.get(&node.1))
        .map(|i| &i.prefix)
    else {
        return BTreeSet::new();
    };
    let mut out = BTreeSet::new();
    for (parent_opt, include_prefix, diag_file, line) in edges {
        let local = join_route_prefix(include_prefix, own);
        let Some(parent) = parent_opt else {
            out.insert(local);
            continue;
        };
        if !seen.insert(parent.clone()) {
            gaps.push((
                diag_file.clone(),
                *line,
                "Cyclic FastAPI include_router mount; mounted route prefix cannot be determined."
                    .into(),
            ));
            continue;
        }
        let gaps_before = gaps.len();
        let parent_prefixes = fastapi_prefixes_for(parent, names, incoming, seen, gaps);
        seen.remove(parent);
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
                Some(FastApiPrefix::Unreadable(_)) => {}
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
    out
}

fn collect_fastapi_mounts(
    facts: &LangFactMap,
    names: &BTreeMap<PathBuf, Names>,
    modules: &Modules,
) -> (FastApiIncoming, FastApiGaps) {
    let mut incoming: BTreeMap<(PathBuf, String), Vec<FastApiEdge>> = BTreeMap::new();
    let mut gaps = Vec::new();
    for (source, scope) in names {
        for inc in &scope.fastapi.includes {
            let prefix = match &inc.prefix {
                FastApiPrefix::Unreadable(line) => {
                    gaps.push((source.clone(), *line, format!(
                        "Cannot resolve FastAPI include_router prefix on line {line}. Mounted route prefixes may be missing."
                    )));
                    continue;
                }
                FastApiPrefix::Literal(prefix) => prefix,
            };
            let parent = resolve_fastapi_ref(facts, names, modules, source, &inc.parent);
            let child = resolve_fastapi_ref(facts, names, modules, source, &inc.child);
            match (parent, child) {
                (Some(parent), Some(child)) => incoming.entry(child).or_default().push((
                    Some(parent), prefix.clone(), source.clone(), inc.line,
                )),
                (Some(_), None) => gaps.push((source.clone(), inc.line, format!(
                    "Cannot resolve FastAPI include_router target on line {}. Mounted route prefixes may be missing.",
                    inc.line
                ))),
                (None, Some(child)) => {
                    gaps.push((source.clone(), inc.line, format!(
                        "Cannot resolve FastAPI include_router receiver on line {}; applying known prefix only.",
                        inc.line
                    )));
                    incoming.entry(child).or_default().push((
                        None, prefix.clone(), source.clone(), inc.line,
                    ));
                }
                (None, None) => {}
            }
        }
        for info in scope.fastapi.routers.values() {
            if let FastApiPrefix::Unreadable(line) = info.prefix {
                gaps.push((source.clone(), line, format!(
                    "Cannot resolve FastAPI router prefix on line {line}. Mounted route prefixes may be missing."
                )));
            }
        }
        for (name, line) in &scope.fastapi.unfollowed_passes {
            gaps.push((source.clone(), *line, format!(
                "FastAPI router {name} is passed to a call that cannot be followed on line {line}. Mounted route prefixes may be missing."
            )));
        }
    }
    (incoming, gaps)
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
    let (incoming, mut gaps) = collect_fastapi_mounts(facts, names, modules);
    for (source, scope) in names {
        if scope.fastapi.local_routes.is_empty() {
            continue;
        }
        let mut by_router: BTreeMap<&str, Vec<&NativeRouteFact>> = BTreeMap::new();
        for (router, route) in &scope.fastapi.local_routes {
            by_router.entry(router.as_str()).or_default().push(route);
        }
        let mut replacements = Vec::new();
        for (router, raw_routes) in by_router {
            let node = (source.clone(), router.to_owned());
            let mut seen = BTreeSet::from([node.clone()]);
            let prefixes = fastapi_prefixes_for(&node, names, &incoming, &mut seen, &mut gaps);
            if prefixes.is_empty() {
                continue;
            }
            for raw in raw_routes {
                let mounted: Vec<_> = prefixes
                    .iter()
                    .map(|p| NativeRouteFact {
                        path: join_route_prefix(p, &raw.path),
                        ..raw.clone()
                    })
                    .collect();
                replacements.push((raw.clone(), mounted));
            }
        }
        if let Some(file) = facts.files.get_mut(source) {
            apply_mount_replacements(file, replacements);
        }
    }
    push_route_diagnostics(facts, gaps);
}
