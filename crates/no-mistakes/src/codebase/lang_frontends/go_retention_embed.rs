//! Track Go struct embedding closures and cross-package embedded consumers.
use super::super::facts::LangFactMap;
use super::retention::Closure;
use super::retention_resolve::SortOutcome;
use super::retention_sort::{is_exported, is_test_go, match_import, sort_member};
use super::{EmbedTarget, Method, Types};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn walk_embeds<'a>(
    owner: &'a str,
    embeds: &BTreeMap<&'a str, Vec<&'a EmbedTarget>>,
    concrete: &BTreeSet<&'a str>,
    generic: &BTreeSet<&'a str>,
) -> (BTreeSet<&'a str>, bool) {
    let (mut ancestors, mut opaque_embed) = (BTreeSet::new(), false);
    let (mut stack, mut visited) = (vec![owner], BTreeSet::from([owner]));
    while let Some(cur) = stack.pop() {
        for item in embeds.get(cur).into_iter().flatten() {
            let EmbedTarget::Local(emb) = *item else {
                opaque_embed = true;
                continue;
            };
            let emb = emb.as_str();
            opaque_embed |= !concrete.contains(emb) || generic.contains(emb);
            if visited.insert(emb) {
                ancestors.insert(emb);
                stack.push(emb);
            }
        }
    }
    (ancestors, opaque_embed)
}

pub(super) fn build_closures<'a>(
    direct: &BTreeMap<&'a str, BTreeSet<&'a Method>>,
    embeds: &BTreeMap<&'a str, Vec<&'a EmbedTarget>>,
    concrete: &BTreeSet<&'a str>,
    generic: &BTreeSet<&'a str>,
) -> BTreeMap<&'a str, Closure<'a>> {
    embeds
        .keys()
        .map(|&owner| {
            let (ancestors, opaque_embed) = walk_embeds(owner, embeds, concrete, generic);
            let mut effective = direct.get(owner).cloned().unwrap_or_default();
            for &anc in &ancestors {
                effective.extend(direct.get(anc).into_iter().flatten().copied());
            }
            (
                owner,
                Closure {
                    ancestors,
                    effective,
                    opaque_embed,
                },
            )
        })
        .collect()
}

pub(super) struct SortSets<'a> {
    pub direct: BTreeSet<&'a str>,
    pub decided: BTreeSet<&'a str>,
    pub opaque: BTreeSet<&'a str>,
    pub effective: BTreeSet<&'a str>,
}

pub(super) fn build_sort_sets<'a>(
    direct_sets: &BTreeMap<&'a str, BTreeSet<&'a Method>>,
    generic_owners: &BTreeSet<&'a str>,
    closures: &BTreeMap<&'a str, Closure<'a>>,
) -> SortSets<'a> {
    let sort_count = |set: &BTreeSet<&Method>| set.iter().filter(|m| sort_member(m)).count();
    let has_opaque = |owner: &str| closures.get(owner).is_some_and(|c| c.opaque_embed);
    let direct: BTreeSet<&str> = direct_sets
        .iter()
        .filter(|(o, s)| !generic_owners.contains(*o) && !has_opaque(o) && sort_count(s) == 3)
        .map(|(&o, _)| o)
        .collect();
    let mut decided: BTreeSet<&str> = direct_sets
        .iter()
        .filter(|(o, s)| !has_opaque(o) && sort_count(s) == 3)
        .map(|(&o, _)| o)
        .collect();
    let mut opaque = BTreeSet::new();
    for (&owner, info) in closures {
        let count = sort_count(&info.effective);
        if !info.opaque_embed && count == 3 {
            decided.insert(owner);
        } else if info.opaque_embed && count > 0 {
            opaque.insert(owner);
        }
    }
    let effective: BTreeSet<&str> = decided.union(&opaque).copied().collect();
    SortSets {
        direct,
        decided,
        opaque,
        effective,
    }
}

pub(super) fn is_decided_sortable(files: &[&Types], ty_name: &str) -> bool {
    let (mut concrete, mut generic) = (BTreeSet::new(), BTreeSet::new());
    let mut embeds = BTreeMap::<&str, Vec<&EmbedTarget>>::new();
    for t in files {
        concrete.extend(t.concrete.iter().map(String::as_str));
        generic.extend(t.generic_owners.iter().map(String::as_str));
        for (owner, target) in &t.embeds {
            embeds.entry(owner.as_str()).or_default().push(target);
        }
    }
    let (ancestors, opaque) = walk_embeds(ty_name, &embeds, &concrete, &generic);
    if opaque {
        return false;
    }
    let mut found = BTreeSet::new();
    for t in files {
        for (owner, sig) in &t.methods {
            if (owner == ty_name || ancestors.contains(owner.as_str())) && sort_member(sig) {
                found.insert(sig.name.as_str());
            }
        }
    }
    found.len() == 3
}

pub(super) fn collect_cross_pkg_embeds<'a>(
    facts: &'a LangFactMap,
    by_pkg: &BTreeMap<(Option<&'a Path>, &'a str), Vec<&'a Types>>,
    target_path: &Path,
    target_pkg: &str,
    out: &mut SortOutcome<'a>,
) {
    let Some(target_mod) = facts
        .files
        .get(target_path)
        .and_then(|f| f.module.as_deref())
    else {
        return;
    };
    for (p, file) in &facts.files {
        if is_test_go(p) {
            continue;
        }
        let Some(types) = file.go_types.as_deref() else {
            continue;
        };
        if p.parent() == target_path.parent() && types.package == target_pkg {
            continue;
        }
        let pkg_files = by_pkg
            .get(&(p.parent(), types.package.as_str()))
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        for (wrapper, embed) in &types.embeds {
            let (alias, ty) = match embed {
                EmbedTarget::Qualified(pkg, ty) => (Some(pkg.as_str()), ty.as_str()),
                EmbedTarget::Local(ty) => (None, ty.as_str()),
                EmbedTarget::Opaque => continue,
            };
            if !is_exported(ty)
                || match_import(facts, file, target_mod, target_pkg, alias).is_none()
            {
                continue;
            }
            out.embedded_cross_pkg.insert(ty);
            record_wrapper_interfaces(pkg_files, wrapper, ty, out);
        }
    }
}

fn record_wrapper_interfaces<'a>(
    pkg_files: &[&'a Types],
    wrapper: &str,
    ty_name: &'a str,
    out: &mut SortOutcome<'a>,
) {
    let direct_names: BTreeSet<&str> = pkg_files
        .iter()
        .flat_map(|t| &t.methods)
        .filter(|(owner, _)| owner == wrapper)
        .map(|(_, sig)| sig.name.as_str())
        .collect();
    for t in pkg_files {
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
