use crate::codebase::lang_frontends::facts::LangFactMap;
use crate::codebase::lang_frontends::http_evidence::{
    apply_mount_replacements, join_route_prefix, push_route_diagnostics, route_pairs_from_facts,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

type HelperKey = (PathBuf, String);
type Edge = (Option<HelperKey>, String);

fn resolve_target(
    caller: &Path,
    call: &GoHelperCall,
    summaries: &BTreeMap<PathBuf, GoFileHttpSummary>,
    by_dir_pkg: &HashMap<(PathBuf, String, String), HelperKey>,
    facts: &LangFactMap,
) -> Option<HelperKey> {
    let caller_sum = summaries.get(caller)?;
    if let Some(alias) = &call.callee_pkg {
        let import_path = caller_sum.imports.get(alias)?;
        let files = facts.files_by_module.get(import_path)?;
        for file in files {
            if let Some(sum) = summaries.get(file) {
                if sum.helpers.iter().any(|h| h.name == call.callee_name) {
                    return Some((file.clone(), call.callee_name.clone()));
                }
            }
        }
        return None;
    }
    let dir = caller.parent()?.to_path_buf();
    let pkg = caller_sum.package_name.as_deref()?;
    by_dir_pkg
        .get(&(dir, pkg.to_owned(), call.callee_name.clone()))
        .cloned()
}

fn collect_prefixes(
    node: &HelperKey,
    incoming: &BTreeMap<HelperKey, Vec<Edge>>,
    unreadable: &BTreeSet<HelperKey>,
    seen: &mut BTreeSet<HelperKey>,
    depth: usize,
) -> (BTreeSet<String>, bool) {
    let mut keep_raw = unreadable.contains(node);
    let Some(edges) = incoming.get(node).filter(|_| depth < 8) else {
        return (BTreeSet::new(), keep_raw);
    };
    let mut out = BTreeSet::new();
    for (caller_opt, seg) in edges {
        let Some(caller_key) = caller_opt else {
            out.insert(seg.clone());
            continue;
        };
        if !seen.insert(caller_key.clone()) {
            continue;
        }
        let (outer, caller_unreadable) =
            collect_prefixes(caller_key, incoming, unreadable, seen, depth + 1);
        seen.remove(caller_key);
        keep_raw |= caller_unreadable;
        if outer.is_empty() {
            out.insert(seg.clone());
        } else {
            for p in outer {
                out.insert(join_route_prefix(&p, seg));
            }
        }
    }
    (out, keep_raw)
}

pub(crate) fn link_cross_file(
    facts: &mut LangFactMap,
    summaries: BTreeMap<PathBuf, GoFileHttpSummary>,
) {
    if !summaries.values().any(|s| !s.calls.is_empty()) {
        return;
    }
    let mut by_dir_pkg = HashMap::new();
    for (path, sum) in &summaries {
        let (Some(dir), Some(pkg)) = (path.parent(), sum.package_name.as_deref()) else {
            continue;
        };
        for h in &sum.helpers {
            by_dir_pkg.insert(
                (dir.to_path_buf(), pkg.to_owned(), h.name.clone()),
                (path.clone(), h.name.clone()),
            );
        }
    }
    let mut incoming: BTreeMap<HelperKey, Vec<Edge>> = BTreeMap::new();
    let mut unreadable: BTreeSet<HelperKey> = BTreeSet::new();
    let mut gaps = Vec::new();
    for (caller, sum) in &summaries {
        if caller
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with("_test.go"))
        {
            continue;
        }
        for call in &sum.calls {
            let target = resolve_target(caller, call, &summaries, &by_dir_pkg, facts);
            match (&call.prefix, target) {
                (GoCallPrefix::Unreadable, Some(target_key)) => {
                    unreadable.insert(target_key);
                    gaps.push((
                        caller.clone(),
                        call.line,
                        format!(
                            "Cannot resolve Go router group prefix passed to {} on line {}. Mounted route prefixes may be missing.",
                            call.callee_name, call.line
                        ),
                    ));
                }
                (GoCallPrefix::Known(seg), Some(target_key)) if target_key.0 != *caller => {
                    let caller_key = call
                        .caller_helper
                        .as_ref()
                        .map(|h| (caller.clone(), h.clone()));
                    incoming
                        .entry(target_key)
                        .or_default()
                        .push((caller_key, seg.clone()));
                }
                (prefix, None) if should_warn_unresolved_go(call, prefix, sum, facts) => {
                    let name = match &call.callee_pkg {
                        Some(pkg) => format!("{pkg}.{}", call.callee_name),
                        None => call.callee_name.clone(),
                    };
                    gaps.push((
                        caller.clone(),
                        call.line,
                        format!(
                            "Cannot resolve Go route registration call `{name}` on line {}. Mounted route prefixes may be missing.",
                            call.line
                        ),
                    ));
                }
                _ => {}
            }
        }
    }
    if incoming.is_empty() && unreadable.is_empty() && gaps.is_empty() {
        return;
    }
    apply_links(facts, &summaries, &incoming, &unreadable, gaps);
}

fn apply_links(
    facts: &mut LangFactMap,
    summaries: &BTreeMap<PathBuf, GoFileHttpSummary>,
    incoming: &BTreeMap<HelperKey, Vec<Edge>>,
    unreadable: &BTreeSet<HelperKey>,
    gaps: Vec<(PathBuf, usize, String)>,
) {
    for (path, sum) in summaries {
        let mut replacements = Vec::new();
        let mut additions = Vec::new();
        for helper in &sum.helpers {
            if helper.routes.is_empty() {
                continue;
            }
            let key = (path.clone(), helper.name.clone());
            let mut seen = BTreeSet::from([key.clone()]);
            let (prefixes, keep_raw) = collect_prefixes(&key, incoming, unreadable, &mut seen, 0);
            if prefixes.is_empty() && !keep_raw {
                continue;
            }
            for raw in &helper.routes {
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
                if helper.locally_mounted {
                    additions.extend(mounted);
                } else {
                    replacements.push((raw.clone(), mounted));
                }
            }
        }
        if let Some(file) = facts.files.get_mut(path) {
            apply_mount_replacements(file, replacements);
            if !additions.is_empty() {
                file.routes.extend(additions);
                file.routes.sort();
                file.routes.dedup();
                file.route_handlers = route_pairs_from_facts(&file.routes);
            }
        }
    }
    push_route_diagnostics(facts, gaps);
}
