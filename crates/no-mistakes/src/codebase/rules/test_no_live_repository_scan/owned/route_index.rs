//! Where an unsafe import or reference sits. The consumed-file set is unchanged.
use crate::codebase::dependencies::extract::ImportKind;
use crate::codebase::ts_resolver::{normalize_path, ImportResolution, VisiblePathLookup};
use crate::codebase::ts_source::module_facts::arguments::{PathProvenance, RouteKind};
use crate::codebase::ts_source::module_facts::TypeScriptModuleFacts;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub(super) struct RouteHit {
    pub(super) file: PathBuf,
    pub(super) start: u32,
    pub(super) line: u32,
    pub(super) kind: RouteKind,
    pub(super) detail: String,
    target: PathBuf,
    pub(super) symbol: Option<String>,
}

pub(super) fn note_resolved(
    hits: &mut Vec<RouteHit>,
    file: &Path,
    provenance: &PathProvenance,
    specifier: &str,
    target: &Path,
    selected: &crate::fx::FxHashSet<u32>,
) -> bool {
    let mut matching = false;
    let mut broad = false;
    for site in &provenance.route_sites {
        if site.detail == specifier && is_import(site.kind) {
            matching = true;
            if selected.contains(&site.start) {
                continue;
            }
            broad = true;
            push(
                hits,
                file,
                site.start,
                site.line,
                site.kind,
                &site.detail,
                target,
            );
        }
    }
    broad || !matching
}

pub(super) fn note_nondirect(
    hits: &mut Vec<RouteHit>,
    file: &Path,
    provenance: &PathProvenance,
    module: &TypeScriptModuleFacts,
    resolver: &dyn ImportResolution,
    workspace: &IndexedWorkspaceMap,
    visible: &dyn VisiblePathLookup,
) {
    for site in &provenance.route_sites {
        if site.kind != RouteKind::NonDirect {
            continue;
        }
        for import in &module.imports {
            let Some(detail) = import
                .bindings
                .iter()
                .find_map(|binding| {
                    (binding.kind == "named" && !binding.type_only && binding.local == site.detail)
                        .then_some(binding.imported.as_str())
                })
                .or_else(|| {
                    import
                        .bindings
                        .iter()
                        .any(|binding| {
                            binding.kind == "named"
                                && !binding.type_only
                                && binding.imported == site.detail
                        })
                        .then_some(site.detail.as_str())
                })
            else {
                continue;
            };
            let class = resolver.classify_import(
                &import.specifier,
                file,
                workspace,
                visible,
                ImportKind::Static,
            );
            if let Some(target) = class.preferred_path() {
                push(hits, file, site.start, site.line, site.kind, detail, target);
            }
        }
    }
}

pub(super) fn link(via: &mut Vec<(PathBuf, PathBuf)>, child: &Path, barrel: &Path) {
    let barrels = forms(barrel);
    for child in forms(child) {
        for barrel in &barrels {
            via.push((child.clone(), barrel.clone()));
        }
    }
}

pub(super) fn targeting_indexes(
    hits: &[RouteHit],
    via: &[(PathBuf, PathBuf)],
    file: &Path,
) -> Vec<usize> {
    let accepted = reachable_forms(via, file);
    let exact = forms(file);
    hits.iter()
        .enumerate()
        .filter(|(_, hit)| {
            let targets = if hit.symbol.is_some() {
                &exact
            } else {
                &accepted
            };
            targets.iter().any(|path| path == &hit.target)
        })
        .map(|(index, _)| index)
        .collect()
}

fn reachable_forms(via: &[(PathBuf, PathBuf)], file: &Path) -> Vec<PathBuf> {
    let mut accepted = Vec::new();
    let mut pending = forms(file);
    while let Some(path) = pending.pop() {
        if accepted.iter().any(|seen| seen == &path) {
            continue;
        }
        for (child, barrel) in via {
            if child == &path {
                pending.push(barrel.clone());
            }
        }
        accepted.push(path);
    }
    accepted
}

fn forms(path: &Path) -> Vec<PathBuf> {
    let mut forms = vec![normalize_path(path)];
    if let Ok(real) = path.canonicalize() {
        let real = normalize_path(&real);
        if real != forms[0] {
            forms.push(real);
        }
    }
    forms
}

pub(super) fn is_import(kind: RouteKind) -> bool {
    matches!(
        kind,
        RouteKind::Namespace
            | RouteKind::Default
            | RouteKind::Dynamic
            | RouteKind::Require
            | RouteKind::ViMock
    )
}

#[path = "route_hit.rs"]
mod hit;
pub(super) use hit::specifier_line;
use hit::push;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "route_index/tests.rs"]
mod tests;
