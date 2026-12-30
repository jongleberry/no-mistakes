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

pub(crate) fn link_cross_file(
    facts: &mut LangFactMap,
    summaries: &BTreeMap<PathBuf, RustFileHttpSummary>,
) {
    use crate::codebase::lang_frontends::http_evidence::{
        apply_mount_replacements, push_route_diagnostics,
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
    let mut gaps: Vec<(PathBuf, usize, String)> = Vec::new();
    for (caller, sum) in summaries {
        let Some(caller_file) = facts.files.get(caller) else {
            continue;
        };
        for mount in &sum.mounts {
            let prefix = match &mount.prefix {
                RocketMountPrefix::Literal(p) => p,
                RocketMountPrefix::Unreadable => {
                    gaps.push((caller.clone(), mount.line, format!(
                        "Cannot resolve Rocket mount prefix on line {}. Mounted route prefixes may be missing.",
                        mount.line
                    )));
                    continue;
                }
            };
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
            for raw_segs in handlers {
                let mut segs = raw_segs.clone();
                if let Some(expanded) = raw_segs.first().and_then(|f| sum.use_aliases.get(f)) {
                    let mut next = expanded.clone();
                    next.extend_from_slice(&raw_segs[1..]);
                    segs = next;
                }
                let local_suffix = if segs.first().is_some_and(|s| s == "self") {
                    segs[1..].join("::")
                } else {
                    segs.join("::")
                };
                let local_key = if mount.inline_mod.is_empty() {
                    local_suffix
                } else {
                    format!("{}::{local_suffix}", mount.inline_mod.join("::"))
                };
                if sum.attr_routes.contains_key(&local_key) {
                    continue;
                }
                let caller_mod = match (caller_file.module.as_deref(), mount.inline_mod.is_empty())
                {
                    (Some(m), false) => Some(format!("{m}.{}", mount.inline_mod.join("."))),
                    (None, false) => Some(mount.inline_mod.join(".")),
                    (Some(m), true) => Some(m.to_owned()),
                    (None, true) => None,
                };
                let Some((target_path, fn_name)) = resolve_in_pkg(
                    caller_file.package.as_deref(),
                    caller_mod.as_deref(),
                    &segs,
                    &by_pkg_mod,
                    summaries,
                    0,
                ) else {
                    gaps.push((caller.clone(), mount.line, format!(
                        "Cannot resolve Rocket mount handler `{}` on line {}. Mounted route prefixes may be missing.",
                        raw_segs.join("::"),
                        mount.line
                    )));
                    continue;
                };
                if target_path != *caller {
                    mounted
                        .entry((target_path, fn_name))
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
        let replacements = raw_routes
            .iter()
            .map(|raw| {
                let expanded = prefixes
                    .iter()
                    .map(|p| NativeRouteFact {
                        path: join_route_prefix(p, &raw.path),
                        ..raw.clone()
                    })
                    .collect();
                (raw.clone(), expanded)
            })
            .collect();
        if let Some(file) = facts.files.get_mut(&target_path) {
            apply_mount_replacements(file, replacements);
        }
    }
    push_route_diagnostics(facts, gaps);
}
