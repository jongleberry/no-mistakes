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
    let Some(target_files) = by_pkg.get(&target_key) else {
        return;
    };
    let target_types: BTreeSet<&str> = target_files
        .iter()
        .flat_map(|t| {
            t.concrete
                .iter()
                .map(String::as_str)
                .chain(t.methods.iter().map(|(owner, _)| owner.as_str()))
        })
        .collect();
    if target_types.is_empty() {
        return;
    }
    let graph = build_embed_graph(facts);
    for ty_name in target_types {
        if !is_exported(ty_name) {
            continue;
        }
        let embedded = (target_key, ty_name);
        let Some(direct) = graph.wrappers.get(&embedded) else {
            continue;
        };
        if direct.iter().any(|key| key.0 != target_key) {
            out.embedded_cross_pkg.insert(ty_name);
        }
        let mut visited = BTreeSet::new();
        let mut stack: Vec<TypeKey<'_>> = direct.iter().copied().collect();
        while let Some(wrapper) = stack.pop() {
            if !visited.insert(wrapper) {
                continue;
            }
            if wrapper.0 != target_key {
                record_wrapper_interfaces(by_pkg, &graph, wrapper, ty_name, out);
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

fn record_wrapper_interfaces<'a>(
    by_pkg: &BTreeMap<PkgKey<'a>, Vec<&'a Types>>,
    graph: &EmbedGraph<'a>,
    wrapper: TypeKey<'a>,
    ty_name: &'a str,
    out: &mut SortOutcome<'a>,
) {
    let (pkg, wrapper_name) = wrapper;
    let Some(pkg_files) = by_pkg.get(&pkg) else {
        return;
    };
    let direct_names: BTreeSet<&str> = pkg_files
        .iter()
        .flat_map(|t| &t.methods)
        .filter(|(owner, _)| owner == wrapper_name)
        .map(|(_, sig)| sig.name.as_str())
        .collect();
    let mut related = BTreeSet::from([pkg]);
    for user in graph
        .type_users
        .get(&wrapper)
        .into_iter()
        .flatten()
        .copied()
    {
        related.insert(user);
        related.extend(graph.imports.get(&user).into_iter().flatten().copied());
    }
    for related_pkg in related {
        for t in by_pkg.get(&related_pkg).into_iter().flatten() {
            let iface_names = t
                .interfaces
                .iter()
                .flat_map(|(_, methods)| methods.iter().map(|m| m.name.as_str()))
                .chain(t.opaque_requirements.iter().map(String::as_str));
            for req_name in iface_names {
                if !direct_names.contains(req_name) {
                    out.cross_pkg_interface_methods.insert((ty_name, req_name));
                }
            }
        }
    }
}
