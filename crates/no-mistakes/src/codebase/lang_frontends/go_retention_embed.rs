//! Track Go struct embedding closures and cross-package embedded consumers.
use super::retention::Closure;
use super::retention_sort::sort_member;
use super::{EmbedTarget, Method, Types};
use std::collections::{BTreeMap, BTreeSet};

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
