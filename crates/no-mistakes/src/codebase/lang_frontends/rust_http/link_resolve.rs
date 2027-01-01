include!("link_targets.rs");

pub(crate) fn link_cross_file(
    facts: &mut LangFactMap,
    summaries: &BTreeMap<PathBuf, RustFileHttpSummary>,
    workspace: &OrdinaryWorkspace,
    mut scopes: RouteScopes,
) {
    use crate::codebase::lang_frontends::http_evidence::{
        apply_mount_replacements, push_route_diagnostics,
    };
    if summaries
        .values()
        .all(|s| s.mounts.is_empty() && s.gaps.is_empty())
    {
        return;
    }
    let targets = target_indexes(summaries, &mut scopes);
    let mut gaps = Vec::new();
    for (path, sum) in summaries {
        gaps.extend(
            sum.gaps
                .iter()
                .map(|(line, msg)| (path.clone(), *line, msg.clone())),
        );
    }
    let mut mounted: BTreeMap<(PathBuf, String), BTreeSet<String>> = BTreeMap::new();
    let mut unreadable: BTreeSet<(PathBuf, String)> = BTreeSet::new();

    let mut unknown = Vec::new();
    for (caller, sum) in summaries {
        for (root, module) in &scopes[caller] {
            for mount in &sum.mounts {
                let handlers: &[Vec<String>] = match &mount.targets {
                    RouteMountTargets::Handlers(h) => h,
                    RouteMountTargets::Service(s) => std::slice::from_ref(s),
                    RouteMountTargets::Unreadable => {
                        unknown.push((root, caller, mount.line));
                        gaps.push((caller.clone(), mount.line, format!(
                        "Cannot resolve Rocket mount routes![] target on line {}. Mounted route prefixes may be missing.",
                        mount.line
                    )));
                        continue;
                    }
                };
                let prefix = match &mount.prefix {
                    RouteMountPrefix::Literal(p) => Some(p),
                    RouteMountPrefix::Unreadable => {
                        gaps.push((caller.clone(), mount.line, format!(
                        "Cannot resolve Rocket mount prefix on line {}. Mounted route prefixes may be missing.",
                        mount.line
                    )));
                        None
                    }
                };
                let mut scope = module.clone();
                scope.extend_from_slice(&mount.inline_mod[sum.module.len()..]);
                let lookup = Lookup {
                    scopes: &targets[root].imports,
                    scope: &scope,
                    block: mount.block.as_ref(),
                };
                for raw_segs in handlers {
                    let resolved = resolve_handler(workspace, &targets, root, &lookup, raw_segs);
                    let Ok(Some((target_path, fn_name))) = resolved else {
                        if resolved.is_err() {
                            let name = raw_segs.join("::");
                            let message = format!("Cannot uniquely resolve Rust route name `{name}` through glob imports.");
                            gaps.push((caller.clone(), mount.line, message));
                            continue;
                        }
                        if matches!(mount.targets, RouteMountTargets::Service(_)) {
                            continue;
                        }
                        if prefix.is_some() {
                            gaps.push((caller.clone(), mount.line, format!(
                            "Cannot resolve Rocket mount handler `{}` on line {}. Mounted route prefixes may be missing.",
                            raw_segs.join("::"),
                            mount.line
                        )));
                        }
                        continue;
                    };
                    if let Some(p) = prefix {
                        mounted
                            .entry((target_path, fn_name))
                            .or_default()
                            .insert(p.clone());
                    } else {
                        if let Some(file) = facts.files.get_mut(caller) {
                            file.mount_handlers.entry(mount.line).or_default().extend(
                                summaries[&target_path].attr_routes[&fn_name]
                                    .iter()
                                    .map(|route| (target_path.clone(), route.clone())),
                            );
                        }
                        unreadable.insert((target_path, fn_name));
                    }
                }
            }
        }
    }
    // A mutable list provides no handler identity. Keep possible handlers
    // local to this target and its library, and never infer a route edge.
    for (root, caller, line) in unknown {
        let library = workspace
            .owner_dir(root)
            .and_then(|dir| workspace.packages[dir].library.as_ref());
        let Some(file) = facts.files.get_mut(caller) else {
            continue;
        };
        let candidates = file.mount_handlers.entry(line).or_default();
        for target in std::iter::once(root)
            .chain(library)
            .filter_map(|r| targets.get(r))
        {
            for handler in target.handlers.values().flatten() {
                if !mounted.contains_key(handler) {
                    let (path, name) = handler;
                    candidates.extend(
                        summaries[path].attr_routes[name]
                            .iter()
                            .map(|route| (path.clone(), route.clone())),
                    );
                }
            }
        }
    }
    // Unreadable-only mounts already retain the raw attributes from extraction.
    let mut grouped = BTreeMap::new();
    for ((target_path, fn_name), prefixes) in mounted {
        let Some(raw_routes) = summaries
            .get(&target_path)
            .and_then(|s| s.attr_routes.get(&fn_name))
        else {
            continue;
        };
        let keep_raw = unreadable.contains(&(target_path.clone(), fn_name));
        let replacements = grouped.entry(target_path).or_insert_with(Vec::new);
        replacements.extend(raw_routes.iter().map(|raw| {
            let mut expanded: Vec<_> = prefixes
                .iter()
                .map(|p| NativeRouteFact {
                    path: join_route_prefix(p, &raw.path),
                    ..raw.clone()
                })
                .collect();
            if keep_raw {
                expanded.push(raw.clone());
            }
            (raw.clone(), expanded)
        }));
    }
    for (target_path, replacements) in grouped {
        if let Some(file) = facts.files.get_mut(&target_path) {
            apply_mount_replacements(file, replacements);
        }
    }
    push_route_diagnostics(facts, gaps);
}
