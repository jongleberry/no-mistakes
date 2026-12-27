//! Project mounts after applying the request's route and test filters.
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
        ..Default::default()
    };
    let mut prefixes = BTreeSet::new();
    let mut pending = vec![(file, String::new(), BTreeSet::new())];
    while let Some((node, suffix, mut seen)) = pending.pop() {
        if !seen.insert(&node.path) {
            let line = file.route_parents[0].2;
            projected
                .route_diagnostics
                .push((line, "Unresolved cyclic Django include".into()));
            continue;
        }
        let mut mounted = false;
        for (parent, prefix, _) in &node.route_parents {
            if included(parent) {
                mounted = true;
                pending.push((&files[parent], format!("{prefix}{suffix}"), seen.clone()));
            }
        }
        if !mounted {
            prefixes.insert(suffix);
        }
    }
    for route in &file.routes {
        if route.line == 0 {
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
    Some(projected)
}
