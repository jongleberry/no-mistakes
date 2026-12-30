#[derive(Default)]
struct Package {
    imports: ScopedUseAliases,
    handlers: HashMap<Vec<String>, (PathBuf, String)>,
}

pub(crate) fn link_cross_file(
    facts: &mut LangFactMap,
    summaries: &BTreeMap<PathBuf, RustFileHttpSummary>,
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
    let mut packages = HashMap::new();
    let mut gaps = Vec::new();
    for (path, sum) in summaries {
        gaps.extend(
            sum.gaps
                .iter()
                .map(|(line, msg)| (path.clone(), *line, msg.clone())),
        );
        let Some(file) = facts.files.get(path) else {
            continue;
        };
        let package = packages
            .entry(file.package.clone())
            .or_insert_with(Package::default);
        package.imports.extend(sum.scoped_use_aliases.clone());
        for key in sum.attr_routes.keys() {
            let mut full = sum.module.clone();
            full.extend(key.split("::").map(str::to_owned));
            package.handlers.insert(full, (path.clone(), key.clone()));
        }
    }
    let mut mounted: BTreeMap<(PathBuf, String), BTreeSet<String>> = BTreeMap::new();
    let mut unreadable: BTreeSet<(PathBuf, String)> = BTreeSet::new();

    for (caller, sum) in summaries {
        let Some(caller_file) = facts.files.get(caller) else {
            continue;
        };
        for mount in &sum.mounts {
            let handlers: &[Vec<String>] = match &mount.targets {
                RouteMountTargets::Handlers(h) => h,
                RouteMountTargets::Service(s) => std::slice::from_ref(s),
                RouteMountTargets::Unreadable => {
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
            let package = &packages[&caller_file.package];
            let lookup = Lookup {
                scopes: &package.imports,
                scope: &mount.inline_mod,
                block: mount.block.as_ref(),
            };
            for raw_segs in handlers {
                let resolved = lookup.resolve(raw_segs, |full| package.handlers.get(full).cloned());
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
                    unreadable.insert((target_path, fn_name));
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
