//! A value can reach an interface directly or through any number of wrappers.
//! Every cross-package embedding also imports the embedded package, so one
//! consumer walk covers both cases, including platform-dependent overrides.
use super::super::super::facts::LangFactMap;
use super::super::retention_resolve::SortOutcome;
use super::super::retention_sort::is_exported;
use super::embed_graph::build_embed_graph;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) fn collect_cross_pkg_embeds<'a>(
    facts: &'a LangFactMap,
    target_path: &Path,
    target_pkg: &str,
    out: &mut SortOutcome<'a>,
) -> BTreeSet<Option<&'a Path>> {
    let target = (target_path.parent(), target_pkg);
    let graph = build_embed_graph(facts);
    // sort.Sort still needs to know whether another package embeds this type.
    for (&(package, ty_name), direct) in &graph.wrappers {
        if package == target && is_exported(ty_name) && direct.iter().any(|key| key.0 != target) {
            out.embedded_cross_pkg.insert(ty_name);
        }
    }

    // Follow consumers first. Walking imports first would join unrelated
    // clients of a shared dependency.
    let source = (target_path.parent(), false);
    let consumers = reachable(&graph.importers, vec![source]);
    let related = reachable(&graph.imports, consumers.iter().copied().collect());
    for key in related {
        for file in graph.files.get(&key).into_iter().flatten() {
            let Some(types) = file.go_types.as_deref() else {
                // The lexical facts survive a syntax error, even if the
                // missing file was the only declaration of the interface.
                out.incomplete.insert(file.path.as_path());
                out.interface_names
                    .extend(file.references.iter().map(String::as_str));
                continue;
            };
            // Local production contracts have precise signature matching.
            if key == source && types.package == target_pkg {
                continue;
            }
            for (_, methods) in &types.interfaces {
                out.interface_names
                    .extend(methods.iter().map(|m| m.name.as_str()));
            }
            out.interface_names
                .extend(types.opaque_requirements.iter().map(String::as_str));
        }
    }
    consumers
        .into_iter()
        .filter(|key| key.1)
        .filter_map(|key| graph.files.get(&key)?.first().map(|f| f.path.parent()))
        .collect()
}

fn reachable<'a>(
    edges: &BTreeMap<(Option<&'a Path>, bool), BTreeSet<(Option<&'a Path>, bool)>>,
    mut pending: Vec<(Option<&'a Path>, bool)>,
) -> BTreeSet<(Option<&'a Path>, bool)> {
    let mut seen = BTreeSet::new();
    while let Some(pkg) = pending.pop() {
        if seen.insert(pkg) {
            pending.extend(edges.get(&pkg).into_iter().flatten().copied());
        }
    }
    seen
}
