use super::super::super::facts::LangFactMap;
use super::super::retention_resolve::SortOutcome;
use super::super::retention_sort::is_exported;
use super::super::Types;
use super::embed_graph::{build_embed_graph, EmbedGraph, PkgKey, TypeKey};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) fn collect_cross_pkg_embeds<'a>(
    facts: &'a LangFactMap,
    by_pkg: &BTreeMap<PkgKey<'a>, Vec<&'a Types>>,
    target_path: &Path,
    target_pkg: &str,
    out: &mut SortOutcome<'a>,
) {
    let target_key = (target_path.parent(), target_pkg);
    let graph = build_embed_graph(facts);
    let mut requirements = BTreeMap::new();
    // Unsupported method signatures need not have a recorded receiver.
    for (&(package, ty_name), direct) in &graph.wrappers {
        if package != target_key {
            continue;
        }
        if is_exported(ty_name) && direct.iter().any(|key| key.0 != target_key) {
            out.embedded_cross_pkg.insert(ty_name);
        }
        let mut visited = BTreeSet::new();
        let mut stack: Vec<TypeKey<'_>> = direct.iter().copied().collect();
        while let Some(wrapper) = stack.pop() {
            if !visited.insert(wrapper) {
                continue;
            }
            if wrapper.0 != target_key {
                let names = requirements
                    .entry(wrapper.0)
                    .or_insert_with(|| related_requirements(by_pkg, &graph, wrapper.0));
                record_wrapper_interfaces(&by_pkg[&wrapper.0], names, wrapper.1, ty_name, out);
            }
            let Some(outers) = graph.wrappers.get(&wrapper) else {
                continue;
            };
            for &outer in outers {
                if outer.0 != wrapper.0 && !is_exported(wrapper.1) {
                    continue;
                }
                stack.push(outer);
            }
        }
    }
}

fn reachable<'a>(
    edges: &BTreeMap<PkgKey<'a>, BTreeSet<PkgKey<'a>>>,
    mut pending: Vec<PkgKey<'a>>,
) -> BTreeSet<PkgKey<'a>> {
    let mut seen = BTreeSet::new();
    while let Some(pkg) = pending.pop() {
        if seen.insert(pkg) {
            pending.extend(edges.get(&pkg).into_iter().flatten().copied());
        }
    }
    seen
}

fn related_requirements<'a>(
    by_pkg: &BTreeMap<PkgKey<'a>, Vec<&'a Types>>,
    graph: &EmbedGraph<'a>,
    pkg: PkgKey<'a>,
) -> BTreeSet<&'a str> {
    // Values can cross re-exports without naming the type. Walk back to consumers
    // before following their imports, so a shared dependency doesn't join unrelated users.
    let consumers = reachable(&graph.importers, vec![pkg]);
    let related = reachable(&graph.imports, consumers.into_iter().collect());
    let mut names = BTreeSet::new();
    for package in related {
        for t in &by_pkg[&package] {
            for (_, methods) in &t.interfaces {
                names.extend(methods.iter().map(|m| m.name.as_str()));
            }
            names.extend(t.opaque_requirements.iter().map(String::as_str));
        }
    }
    names
}

fn record_wrapper_interfaces<'a>(
    pkg_files: &[&'a Types],
    names: &BTreeSet<&'a str>,
    wrapper_name: &str,
    ty_name: &'a str,
    out: &mut SortOutcome<'a>,
) {
    let direct_names: BTreeSet<&str> = pkg_files
        .iter()
        .flat_map(|t| &t.methods)
        .filter(|(owner, _)| owner == wrapper_name)
        .map(|(_, sig)| sig.name.as_str())
        .collect();
    for &name in names.difference(&direct_names) {
        out.cross_pkg_interface_methods.insert((ty_name, name));
    }
}
