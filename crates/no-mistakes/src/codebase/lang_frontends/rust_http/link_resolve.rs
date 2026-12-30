fn resolve_module_path(caller_mod: Option<&str>, mod_segs: &[String]) -> Option<Option<String>> {
    let mut parts: Vec<String> = caller_mod
        .map(|m| m.split('.').map(str::to_owned).collect())
        .unwrap_or_default();
    let mut iter = mod_segs.iter().peekable();
    if iter.peek().is_some_and(|s| s.as_str() == "crate") {
        parts.clear();
        iter.next();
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

fn resolve_in_pkg(
    caller_pkg: Option<&str>,
    caller_mod: Option<&str>,
    segs: &[String],
    by_pkg_mod: &HashMap<(Option<&str>, Option<&str>), &Path>,
    summaries: &BTreeMap<PathBuf, RustFileHttpSummary>,
    hop: u8,
) -> Option<(PathBuf, String)> {
    let (fn_name, mod_segs) = segs.split_last()?;
    if mod_segs.is_empty() {
        return None;
    }
    let target_mod = resolve_module_path(caller_mod, mod_segs)?;
    let &target_path = by_pkg_mod.get(&(caller_pkg, target_mod.as_deref()))?;
    let target_sum = summaries.get(target_path)?;
    if target_sum.attr_routes.contains_key(fn_name) {
        return Some((target_path.to_path_buf(), fn_name.clone()));
    }
    if hop == 0 {
        if let Some(reexport) = target_sum.use_aliases.get(fn_name) {
            return resolve_in_pkg(
                caller_pkg,
                target_mod.as_deref(),
                reexport,
                by_pkg_mod,
                summaries,
                1,
            );
        }
    }
    None
}

fn caller_module_name(base: Option<&str>, inline_mod: &[String]) -> Option<String> {
    match (base, inline_mod.is_empty()) {
        (Some(m), false) => Some(format!("{m}.{}", inline_mod.join("."))),
        (None, false) => Some(inline_mod.join(".")),
        (Some(m), true) => Some(m.to_owned()),
        (None, true) => None,
    }
}

pub(crate) fn link_cross_file(
    facts: &mut LangFactMap,
    summaries: &BTreeMap<PathBuf, RustFileHttpSummary>,
) {
    use super::resolve::{expand_use_alias, resolve_local_key};
    use crate::codebase::lang_frontends::http_evidence::{
        apply_mount_replacements, push_route_diagnostics, route_pairs_from_facts,
    };
    if !summaries.values().any(|s| !s.mounts.is_empty()) {
        return;
    }
    let by_pkg_mod: HashMap<(Option<&str>, Option<&str>), &Path> = facts
        .files
        .iter()
        .map(|(p, f)| ((f.package.as_deref(), f.module.as_deref()), p.as_path()))
        .collect();
    let mut mounted: BTreeMap<(PathBuf, String), BTreeSet<String>> = BTreeMap::new();
    let mut unreadable: BTreeSet<(PathBuf, String)> = BTreeSet::new();
    let mut gaps: Vec<(PathBuf, usize, String)> = Vec::new();
    for (caller, sum) in summaries {
        let Some(caller_file) = facts.files.get(caller) else {
            continue;
        };
        for mount in &sum.mounts {
            let handlers = match &mount.targets {
                RocketMountTargets::Handlers(h) => h,
                RocketMountTargets::Unreadable => {
                    gaps.push((caller.clone(), mount.line, format!(
                        "Cannot resolve Rocket mount routes![] target on line {}. Mounted route prefixes may be missing.",
                        mount.line
                    )));
                    continue;
                }
            };
            let prefix = match &mount.prefix {
                RocketMountPrefix::Literal(p) => Some(p),
                RocketMountPrefix::Unreadable => {
                    gaps.push((caller.clone(), mount.line, format!(
                        "Cannot resolve Rocket mount prefix on line {}. Mounted route prefixes may be missing.",
                        mount.line
                    )));
                    None
                }
            };
            let caller_mod = caller_module_name(caller_file.module.as_deref(), &mount.inline_mod);
            for raw_segs in handlers {
                if let Some(key) = resolve_local_key(
                    raw_segs,
                    &mount.inline_mod,
                    &sum.scoped_use_aliases,
                    &sum.attr_routes,
                ) {
                    if prefix.is_none() {
                        unreadable.insert((caller.clone(), key));
                    }
                    continue;
                }
                let (segs, _) =
                    expand_use_alias(raw_segs, sum.scoped_use_aliases.get(&mount.inline_mod));
                let Some((target_path, fn_name)) = resolve_in_pkg(
                    caller_file.package.as_deref(),
                    caller_mod.as_deref(),
                    &segs,
                    &by_pkg_mod,
                    summaries,
                    0,
                ) else {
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
    let handled: BTreeSet<(PathBuf, String)> = mounted.keys().cloned().collect();
    for ((target_path, fn_name), prefixes) in mounted {
        let Some(raw_routes) = summaries
            .get(&target_path)
            .and_then(|s| s.attr_routes.get(&fn_name))
        else {
            continue;
        };
        let keep_raw = unreadable.contains(&(target_path.clone(), fn_name));
        let replacements = raw_routes
            .iter()
            .map(|raw| {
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
            })
            .collect();
        if let Some(file) = facts.files.get_mut(&target_path) {
            apply_mount_replacements(file, replacements);
        }
    }
    for (target_path, fn_name) in unreadable.difference(&handled) {
        let Some(raw_routes) = summaries
            .get(target_path)
            .and_then(|s| s.attr_routes.get(fn_name))
        else {
            continue;
        };
        if let Some(file) = facts.files.get_mut(target_path) {
            file.routes.extend(raw_routes.iter().cloned());
            file.routes.sort();
            file.routes.dedup();
            file.route_handlers = route_pairs_from_facts(&file.routes);
        }
    }
    push_route_diagnostics(facts, gaps);
}
