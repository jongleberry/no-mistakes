//! Track Go struct embedding closures and cross-package embedded consumers.
use super::super::facts::LangFactMap;
use super::retention::Closure;
use super::retention_sort::{is_test_go, sort_member};
use super::{EmbedTarget, Method, Types};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) type PkgMap<'a> =
    BTreeMap<(Option<&'a Path>, &'a str), (Vec<&'a Types>, Vec<&'a Types>)>;

pub(super) fn build_pkg_map<'a>(facts: &'a LangFactMap) -> PkgMap<'a> {
    let mut by_pkg: PkgMap<'a> = BTreeMap::new();
    for (p, file) in &facts.files {
        if let Some(types) = file.go_types.as_deref() {
            let entry = by_pkg
                .entry((p.parent(), types.package.as_str()))
                .or_default();
            if is_test_go(p) {
                entry.1.push(types);
            } else {
                entry.0.push(types);
            }
        }
    }
    by_pkg
}

#[path = "go_retention_embed_cross.rs"]
mod embed_cross;
#[path = "go_retention_embed_graph.rs"]
mod embed_graph;
pub(super) use embed_cross::collect_cross_pkg_embeds;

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

pub(super) struct PkgIndex<'a> {
    pub direct_sets: BTreeMap<&'a str, BTreeSet<&'a Method>>,
    pub generic_owners: BTreeSet<&'a str>,
    pub closures: BTreeMap<&'a str, Closure<'a>>,
    pub sort_sets: SortSets<'a>,
}

pub(super) fn build_pkg_index<'a>(files: &[&'a Types]) -> PkgIndex<'a> {
    let mut direct_sets = BTreeMap::<&'a str, BTreeSet<&'a Method>>::new();
    let (mut generic_owners, mut concrete_types) = (BTreeSet::new(), BTreeSet::new());
    let mut embeds = BTreeMap::<&'a str, Vec<&'a EmbedTarget>>::new();
    for t in files {
        concrete_types.extend(t.concrete.iter().map(String::as_str));
        generic_owners.extend(t.generic_owners.iter().map(String::as_str));
        for (owner, sig) in &t.methods {
            direct_sets.entry(owner.as_str()).or_default().insert(sig);
        }
        for (owner, embedded) in &t.embeds {
            embeds.entry(owner.as_str()).or_default().push(embedded);
        }
    }
    let closures = build_closures(&direct_sets, &embeds, &concrete_types, &generic_owners);
    let sort_sets = build_sort_sets(&direct_sets, &generic_owners, &closures);
    PkgIndex {
        direct_sets,
        generic_owners,
        closures,
        sort_sets,
    }
}

pub(super) fn is_decided_sortable(prod: &[&Types], extra: &[&Types], ty_name: &str) -> bool {
    let (mut concrete, mut generic) = (BTreeSet::new(), BTreeSet::new());
    let mut embeds = BTreeMap::<&str, Vec<&EmbedTarget>>::new();
    for t in prod.iter().chain(extra).copied() {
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
    for t in prod.iter().chain(extra).copied() {
        for (owner, sig) in &t.methods {
            if (owner == ty_name || ancestors.contains(owner.as_str())) && sort_member(sig) {
                found.insert(sig.name.as_str());
            }
        }
    }
    found.len() == 3
}
