//! Project mounts, skipping parents excluded by the request's test filter.
use super::LangFileFacts;
use crate::codebase::lang_frontends::NativeRouteFact;
use no_mistakes_invocation::RepoPath;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(crate) fn project(
    file: &LangFileFacts,
    files: &BTreeMap<PathBuf, LangFileFacts>,
    included: impl Fn(&Path) -> bool,
) -> Option<LangFileFacts> {
    project_with_observer(file, files, included, |_| {})
}

pub(super) fn project_with_observer(
    file: &LangFileFacts,
    files: &BTreeMap<PathBuf, LangFileFacts>,
    included: impl Fn(&Path) -> bool,
    mut observe: impl FnMut(&Path),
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
    // Shared includes can reach the same module with the same suffix
    // exponentially often. Distinct suffixes still need distinct routes.
    let mut visited = BTreeSet::new();
    let mut pending = vec![(file, String::new(), BTreeSet::new())];
    while let Some((node, suffix, mut seen)) = pending.pop() {
        if !seen.insert(&node.path) || !visited.insert((&node.path, suffix.clone())) {
            continue;
        }
        observe(&node.path);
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
                if let Some(prefix) = prefix {
                    pending.push((&files[parent], format!("{prefix}{suffix}"), seen.clone()));
                } else {
                    // Keep the gap visible when only this child is requested.
                    let source = RepoPath::slash_os_display(Path::new(
                        parent.file_name().unwrap_or_default(),
                    ));
                    let site = file.routes.first().map_or(1, |route| route.line);
                    let message = format!(
                        "Unresolved Django mount in {source}:{line}. HTTP callers may be missing."
                    );
                    projected.route_diagnostics.push((site, message));
                }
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
            let path = format!("{prefix}{}", route.path);
            projected
                .route_handlers
                .push((path.clone(), route.handler.clone()));
            projected.routes.push(NativeRouteFact {
                path,
                ..route.clone()
            });
        }
    }
    projected.route_diagnostics.sort();
    projected.route_diagnostics.dedup();
    Some(projected)
}
