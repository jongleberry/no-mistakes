fn resolve_module_path(caller_mod: Option<&str>, mod_segs: &[String]) -> Option<Option<String>> {
    let mut parts: Vec<String> = caller_mod
        .map(|m| m.split('.').map(str::to_owned).collect())
        .unwrap_or_default();
    let mut iter = mod_segs.iter().peekable();
    if let Some(first) = iter.peek() {
        match first.as_str() {
            "crate" => {
                parts.clear();
                iter.next();
            }
            "self" => {
                iter.next();
            }
            _ => {}
        }
    }
    for seg in iter {
        if seg == "super" {
            parts.pop()?;
        } else if seg != "self" {
            parts.push(seg.clone());
        }
    }
    Some((!parts.is_empty()).then(|| parts.join(".")))
}

pub(crate) fn link_cross_file(
    facts: &mut LangFactMap,
    summaries: &BTreeMap<PathBuf, RustFileHttpSummary>,
) {
    if !summaries.values().any(|s| !s.mounts.is_empty()) {
        return;
    }
    let mut by_pkg_mod: HashMap<(Option<&str>, Option<&str>), &Path> = HashMap::new();
    for (path, file) in &facts.files {
        by_pkg_mod.insert((file.package.as_deref(), file.module.as_deref()), path.as_path());
    }
    let mut mounted: BTreeMap<(PathBuf, String), BTreeSet<String>> = BTreeMap::new();
    let mut gaps: Vec<(PathBuf, usize, String)> = Vec::new();
    for (caller, sum) in summaries {
        let Some(caller_file) = facts.files.get(caller) else {
            continue;
        };
        for mount in &sum.mounts {
            let prefix = match &mount.prefix {
                RocketMountPrefix::Literal(p) => p,
                RocketMountPrefix::Unreadable => {
                    gaps.push((
                        caller.clone(),
                        mount.line,
                        format!(
                            "Cannot resolve Rocket mount prefix on line {}. Mounted route prefixes may be missing.",
                            mount.line
                        ),
                    ));
                    continue;
                }
            };
            let handlers = match &mount.targets {
                RocketMountTargets::Handlers(h) => h,
                RocketMountTargets::Unreadable => {
                    gaps.push((
                        caller.clone(),
                        mount.line,
                        format!(
                            "Cannot resolve Rocket mount routes![] target on line {}. Mounted route prefixes may be missing.",
                            mount.line
                        ),
                    ));
                    continue;
                }
            };
            for raw_segs in handlers {
                let mut segs = raw_segs.clone();
                if let Some(expanded) = raw_segs.first().and_then(|f| sum.use_aliases.get(f)) {
                    let mut next = expanded.clone();
                    next.extend_from_slice(&raw_segs[1..]);
                    segs = next;
                }
                if segs.len() == 1 && sum.attr_routes.contains_key(&segs[0]) {
                    continue;
                }
                let Some((fn_name, mod_segs)) = segs.split_last() else {
                    continue;
                };
                if mod_segs.is_empty() {
                    continue;
                }
                let Some(target_mod) =
                    resolve_module_path(caller_file.module.as_deref(), mod_segs)
                else {
                    continue;
                };
                let Some(&target_path) =
                    by_pkg_mod.get(&(caller_file.package.as_deref(), target_mod.as_deref()))
                else {
                    continue;
                };
                if target_path == caller.as_path() {
                    continue;
                }
                if summaries
                    .get(target_path)
                    .is_some_and(|s| s.attr_routes.contains_key(fn_name))
                {
                    mounted
                        .entry((target_path.to_path_buf(), fn_name.clone()))
                        .or_default()
                        .insert(prefix.clone());
                }
            }
        }
    }
    for ((target_path, fn_name), prefixes) in mounted {
        let Some(raw_routes) = summaries
            .get(&target_path)
            .and_then(|s| s.attr_routes.get(&fn_name))
        else {
            continue;
        };
        let Some(file) = facts.files.get_mut(&target_path) else {
            continue;
        };
        for raw in raw_routes {
            file.routes.retain(|r| r != raw);
            for prefix in &prefixes {
                file.routes.push(NativeRouteFact {
                    path: join_route_prefix(prefix, &raw.path),
                    ..raw.clone()
                });
            }
        }
        file.routes.sort();
        file.routes.dedup();
        file.route_handlers = route_pairs_from_facts(&file.routes);
    }
    for (file, line, message) in gaps {
        if let Some(entry) = facts.files.get_mut(&file) {
            entry.route_diagnostics.push((line, message));
            entry.route_diagnostics.sort();
            entry.route_diagnostics.dedup();
        }
    }
}
