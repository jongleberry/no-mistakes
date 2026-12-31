use crate::codebase::lang_frontends::facts::LangFactMap;
use crate::codebase::lang_frontends::http_evidence::{
    apply_mount_replacements, join_route_prefix, push_route_diagnostics, route_pairs_from_facts,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

type HelperKey = (PathBuf, String);
type Incoming<'a> = BTreeMap<HelperKey, Vec<(&'a Path, &'a GoHelperCall)>>;
type Gaps = Vec<(PathBuf, usize, String)>;

include!("link_target.rs");

fn collect_prefixes(
    node: &HelperKey,
    slot: usize,
    incoming: &Incoming<'_>,
    seen: &mut BTreeSet<(HelperKey, usize)>,
    gaps: &mut Gaps,
) -> (BTreeSet<String>, bool) {
    let mut keep_raw = false;
    let mut out = BTreeSet::new();
    for &(caller, call) in incoming.get(node).into_iter().flatten() {
        let arg = super::env::argument(&call.arguments, slot);
        let Some(seg) = arg
            .prefix()
            .filter(|_| !matches!(arg, RouterState::UnknownParameter))
        else {
            keep_raw = true;
            let message = format!(
                "Cannot resolve Go router group prefix passed to {} at argument {} on line {}. Mounted route prefixes may be missing.",
                call.callee_name, slot + 1, call.line
            );
            gaps.push((caller.to_owned(), call.line, message));
            continue;
        };
        let upstream = call
            .caller_helper
            .as_ref()
            .zip(arg.slot())
            .map(|(name, index)| ((caller.to_owned(), name.clone()), index));
        // Direct local mounts are already expanded by the walker. Preserve these
        // edges for downstream calls, where the caller's slot may change.
        if caller == node.0
            && seen.len() == 1
            && !upstream.as_ref().is_some_and(|key| seen.contains(key))
        {
            continue;
        }
        let Some(key) = upstream else {
            out.insert(seg.to_owned());
            continue;
        };
        if seen.len() > 8 || !seen.insert(key.clone()) {
            let (_, name) = &key.0;
            let message = format!(
                "Cannot resolve cyclic or deep Go router helper chain through {name}. Keeping the unmounted route."
            );
            gaps.push((caller.to_owned(), call.line, message));
            keep_raw = true;
            continue;
        }
        let (outer, unreadable) = collect_prefixes(&key.0, key.1, incoming, seen, gaps);
        seen.remove(&key);
        keep_raw |= unreadable;
        if outer.is_empty() && !unreadable {
            out.insert(seg.to_owned());
        } else {
            out.extend(outer.iter().map(|p| join_route_prefix(p, seg)));
        }
    }
    (out, keep_raw)
}

pub(crate) fn link_cross_file(
    facts: &mut LangFactMap,
    mut summaries: BTreeMap<PathBuf, GoFileHttpSummary>,
) {
    if !summaries
        .values()
        .any(|s| !s.calls.is_empty() || !s.gaps.is_empty())
    {
        return;
    }
    bind_imports(&mut summaries, facts);
    let mut by_dir_pkg = HelperIndex::new();
    for (path, sum) in &summaries {
        let (Some(dir), Some(pkg)) = (path.parent(), sum.package_name.as_deref()) else {
            continue;
        };
        for h in &sum.helpers {
            by_dir_pkg
                .entry((dir.to_path_buf(), pkg.to_owned(), h.name.clone()))
                .and_modify(|target| *target = None)
                .or_insert_with(|| Some((path.clone(), h.name.clone())));
        }
    }
    let mut incoming = Incoming::new();
    let mut gaps = Vec::new();
    for (caller, sum) in &summaries {
        if caller
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with("_test.go"))
        {
            continue;
        }
        gaps.extend(sum.gaps.iter().map(|line| {
            (
                caller.clone(),
                *line,
                "Cannot determine Go router parameter. Keeping the unmounted route.".to_owned(),
            )
        }));
        for call in &sum.calls {
            let target = resolve_target(caller, call, &summaries, &by_dir_pkg, facts);
            match target {
                Some(key) => incoming.entry(key).or_default().push((caller, call)),
                None if !call.arguments.is_empty()
                    && should_warn_unresolved_go(call, sum, facts) =>
                {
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
    if incoming.is_empty() && gaps.is_empty() {
        return;
    }
    apply_links(facts, &summaries, &incoming, gaps);
}

fn apply_links(
    facts: &mut LangFactMap,
    summaries: &BTreeMap<PathBuf, GoFileHttpSummary>,
    incoming: &Incoming<'_>,
    mut gaps: Vec<(PathBuf, usize, String)>,
) {
    for (path, sum) in summaries {
        let mut replacements = Vec::new();
        let mut additions = Vec::new();
        for helper in &sum.helpers {
            let key = (path.clone(), helper.name.clone());
            for (&slot, routes) in &helper.routes {
                let mut seen = BTreeSet::from([(key.clone(), slot)]);
                let start = gaps.len();
                let (prefixes, keep_raw) =
                    collect_prefixes(&key, slot, incoming, &mut seen, &mut gaps);
                record_handlers(facts, &gaps[start..], path, routes);
                if prefixes.is_empty() && !keep_raw {
                    continue;
                }
                for raw in routes {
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
    gaps.sort();
    gaps.dedup();
    push_route_diagnostics(facts, gaps);
}
