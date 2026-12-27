use super::super::names::Names;
use super::{Found, Kind, Trace};
use crate::fx::{fx_map, FxHashMap};
use std::path::Path;

/// Maps `owner_decl_file -> type_name -> member_name -> impl_files`.
pub(super) type ImplIndex<'a> =
    FxHashMap<&'a Path, FxHashMap<&'a str, FxHashMap<&'a str, Vec<&'a Path>>>>;

pub(super) fn build_impl_index<'a>(names: &Names<'a>) -> ImplIndex<'a> {
    let mut index: ImplIndex<'a> = fx_map();
    let mut trace = Trace::new(names);
    for (&impl_file, &parsed) in &names.parsed {
        let Some(mounts) = names.mounts.get(impl_file) else {
            continue;
        };
        for (owner_path, members) in &parsed.inherent_impls {
            let Some(nodes) = mounts.get(&owner_path.scope) else {
                continue;
            };
            for &node in nodes {
                if let Some(hits) = trace.resolve(node, impl_file, owner_path, Kind::Other) {
                    for hit in hits {
                        if let Found::Item(decl_file, type_name) = hit {
                            let by_member = index.entry(decl_file).or_default().entry(type_name);
                            let by_member = by_member.or_default();
                            for member in members {
                                let files = by_member.entry(member.as_str()).or_default();
                                if !files.contains(&impl_file) {
                                    files.push(impl_file);
                                }
                            }
                        }
                    }
                }
                trace.files.clear();
                trace.hops.clear();
            }
        }
    }
    inherit_alias_members(names, &mut index);
    index
}

/// Resolve each alias in its declaring module. Propagate only the members of
/// the resolved owner, preserving the alias itself as a distinct symbol.
fn inherit_alias_members<'a>(names: &Names<'a>, index: &mut ImplIndex<'a>) {
    let mut aliases = Vec::new();
    for (&file, parsed) in &names.parsed {
        let Some(mounts) = names.mounts.get(file) else {
            continue;
        };
        for (alias, path) in &parsed.type_aliases {
            if path.block.is_some() {
                continue;
            }
            for &node in mounts.get(&path.scope).into_iter().flatten() {
                let Some(hits) = Trace::new(names).resolve(node, file, path, Kind::Other) else {
                    continue;
                };
                if let [Found::Item(owner, name)] = hits.as_slice() {
                    aliases.push((file, alias.as_str(), *owner, *name));
                }
            }
        }
    }
    // Each pass consumes at least one alias or stops, including on cycles.
    loop {
        let before = aliases.len();
        aliases.retain(|&(file, alias, owner, name)| {
            let Some(members) = index.get(owner).and_then(|types| types.get(name)) else {
                return true;
            };
            let inherited = members.clone();
            index
                .entry(file)
                .or_default()
                .entry(alias)
                .or_default()
                .extend(inherited);
            false
        });
        if aliases.len() == before {
            break;
        }
    }
}

pub(super) fn filter_pure_reexports(
    links: &[(std::path::PathBuf, super::Targets)],
    facts: &mut crate::codebase::lang_frontends::LangFactMap,
) {
    let trait_targets: crate::fx::FxHashSet<(&Path, &str)> = facts
        .files
        .iter()
        .flat_map(|(path, file)| {
            file.declarations
                .iter()
                .zip(&file.declaration_kinds)
                .filter(|(_, kind)| matches!(**kind, "interface" | "re-export"))
                .map(move |(name, _)| (path.as_path(), name.as_str()))
        })
        .collect();
    let kept: Vec<_> = links
        .iter()
        .map(|(file_path, targets)| {
            let has_method = facts
                .rust_members
                .get(file_path)
                .is_some_and(|m| !m.method_calls.is_empty());
            let pure = targets
                .pure_reexports
                .iter()
                .filter(|(src, orig, _)| {
                    !has_method || !trait_targets.contains(&(src.as_path(), orig.as_str()))
                })
                .cloned()
                .collect::<Vec<_>>();
            (file_path.clone(), pure)
        })
        .collect();
    for (file_path, pure) in kept {
        if let Some(members) = facts.rust_members.get_mut(&file_path) {
            members.pure_reexports = pure;
        }
    }
}
