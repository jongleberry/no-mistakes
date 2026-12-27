//! Project mounts, skipping parents excluded by the request's test filter.
use super::LangFileFacts;
use crate::codebase::lang_frontends::NativeRouteFact;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(crate) fn project(
    file: &LangFileFacts,
    files: &BTreeMap<PathBuf, LangFileFacts>,
    included: impl Fn(&Path) -> bool,
) -> Option<LangFileFacts> {
    if file.route_parents.is_empty() {
        return None;
    }
    let mut projected = LangFileFacts {
        path: file.path.clone(),
        route_diagnostics: file.route_diagnostics.clone(),
        route_handlers: if file.routes.is_empty() {
            file.route_handlers.clone()
        } else {
            Vec::new()
        },
        ..Default::default()
    };
    let mut prefixes = BTreeSet::new();
    let mut pending = vec![(file, String::new(), BTreeSet::new())];
    while let Some((node, suffix, mut seen)) = pending.pop() {
        if !seen.insert(&node.path) {
            continue;
        }
        let mut mounted = false;
        for (parent, prefix, line) in &node.route_parents {
            if included(parent) {
                mounted = true;
                if parent == &file.path {
                    projected
                        .route_diagnostics
                        .push((*line, "Unresolved cyclic Django include".into()));
                    continue;
                }
                pending.push((&files[parent], format!("{prefix}{suffix}"), seen.clone()));
            }
        }
        if !mounted {
            prefixes.insert(suffix);
        }
    }
    // Only Django entries have cross-file handler lookups. Decorators
    // retain their own paths even in a mounted URLconf.
    let django: BTreeSet<_> = file
        .route_handlers
        .iter()
        .map(|(path, handler)| (path, handler))
        .collect();
    for route in &file.routes {
        if !django.contains(&(&route.path, &route.handler)) {
            projected.routes.push(route.clone());
            continue;
        }
        for prefix in &prefixes {
            projected.routes.push(NativeRouteFact {
                path: format!("{prefix}{}", route.path),
                ..route.clone()
            });
        }
    }
    projected.route_diagnostics.sort();
    projected.route_diagnostics.dedup();
    Some(projected)
}
