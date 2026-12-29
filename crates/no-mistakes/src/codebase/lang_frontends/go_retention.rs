//! Index the standard sort contract and local interface implementations.
//! Reuse the same normalized signatures as the Go interface graph.
use super::super::facts::LangFactMap;
use super::retention_resolve::resolve_sort_calls;
use super::retention_sort::{is_exported, is_test_go, sort_member};
use super::{Method, Types};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Default)]
pub(crate) struct Contracts<'a> {
    pub retained: BTreeSet<&'a str>,
    pub possible: BTreeSet<&'a str>,
}

struct Closure<'a> {
    ancestors: BTreeSet<&'a str>,
    effective: BTreeSet<&'a Method>,
    opaque_embed: bool,
}

fn shadows<'a>(direct: &BTreeMap<&'a str, BTreeSet<&'a Method>>, owner: &str, name: &str) -> bool {
    direct
        .get(owner)
        .is_some_and(|set| set.iter().any(|m| m.name == name))
}

fn build_closures<'a>(
    direct: &BTreeMap<&'a str, BTreeSet<&'a Method>>,
    embeds: &BTreeMap<&'a str, Vec<Option<&'a str>>>,
    concrete: &BTreeSet<&'a str>,
    generic: &BTreeSet<&'a str>,
) -> BTreeMap<&'a str, Closure<'a>> {
    embeds
        .keys()
        .map(|&owner| {
            let (mut ancestors, mut opaque_embed) = (BTreeSet::new(), false);
            let (mut stack, mut visited) = (vec![owner], BTreeSet::from([owner]));
            while let Some(cur) = stack.pop() {
                for item in embeds.get(cur).into_iter().flatten() {
                    let Some(emb) = *item else {
                        opaque_embed = true;
                        continue;
                    };
                    opaque_embed |= !concrete.contains(emb) || generic.contains(emb);
                    if visited.insert(emb) {
                        ancestors.insert(emb);
                        stack.push(emb);
                    }
                }
            }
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

pub(crate) fn contracts<'a>(facts: &'a LangFactMap, path: &Path) -> Contracts<'a> {
    let mut result = Contracts::default();
    let Some(target) = facts.files.get(path).and_then(|f| f.go_types.as_deref()) else {
        return result;
    };
    if target.methods.is_empty() && target.opaque_methods.is_empty() {
        return result;
    }
    let package: Vec<&Types> = facts
        .files
        .iter()
        .filter(|(p, _)| p.parent() == path.parent() && !is_test_go(p))
        .filter_map(|(_, f)| f.go_types.as_deref())
        .filter(|t| t.package == target.package)
        .collect();
    let mut direct_sets = BTreeMap::<&str, BTreeSet<&Method>>::new();
    let (mut generic_owners, mut concrete_types) = (BTreeSet::new(), BTreeSet::new());
    let mut embeds = BTreeMap::<&str, Vec<Option<&str>>>::new();
    for t in &package {
        concrete_types.extend(t.concrete.iter().map(String::as_str));
        generic_owners.extend(t.generic_owners.iter().map(String::as_str));
        for (owner, sig) in &t.methods {
            direct_sets.entry(owner.as_str()).or_default().insert(sig);
        }
        for (owner, embedded) in &t.embeds {
            embeds
                .entry(owner.as_str())
                .or_default()
                .push(embedded.as_deref());
        }
    }
    // Preserve possible uses without contributing unverified graph edges.
    let opaque: BTreeSet<&str> = package
        .iter()
        .flat_map(|t| t.opaque_requirements.iter().map(String::as_str))
        .collect();
    let required: BTreeSet<&str> = package
        .iter()
        .flat_map(|t| &t.interfaces)
        .flat_map(|(_, methods)| methods.iter().map(|m| m.name.as_str()))
        .collect();
    for name in &target.opaque_methods {
        if opaque.contains(name.as_str()) || required.contains(name.as_str()) {
            result.possible.insert(name);
        }
    }
    let closures = build_closures(&direct_sets, &embeds, &concrete_types, &generic_owners);
    let sort_count = |set: &BTreeSet<&Method>| set.iter().filter(|m| sort_member(m)).count();
    let direct_sortable: BTreeSet<&str> = direct_sets
        .iter()
        .filter(|(owner, set)| !generic_owners.contains(*owner) && sort_count(set) == 3)
        .map(|(&owner, _)| owner)
        .collect();
    let mut effective_sortable: BTreeSet<&str> = direct_sets
        .iter()
        .filter(|(_, set)| sort_count(set) == 3)
        .map(|(&owner, _)| owner)
        .collect();
    for (&owner, info) in &closures {
        let count = sort_count(&info.effective);
        if count == 3 || (info.opaque_embed && count > 0) {
            effective_sortable.insert(owner);
        }
    }
    let sort = resolve_sort_calls(
        facts,
        path,
        &target.package,
        &direct_sortable,
        &effective_sortable,
    );
    let interfaces: Vec<&[Method]> = package
        .iter()
        .flat_map(|t| t.interfaces.iter().map(|(_, req)| req.as_slice()))
        .collect();
    let sort_possible = |owner: &str| {
        sort.possible.contains(owner)
            || (effective_sortable.contains(owner)
                && (sort.unresolved_same_pkg || (sort.unresolved_cross_pkg && is_exported(owner))))
    };
    for (owner, sig) in &target.methods {
        let (owner, name) = (owner.as_str(), sig.name.as_str());
        if opaque.contains(name) {
            result.possible.insert(name);
        }
        if direct_sets.get(owner).is_some_and(|set| {
            interfaces
                .iter()
                .any(|req| req.contains(sig) && req.iter().all(|m| set.contains(m)))
        }) {
            let bucket = if generic_owners.contains(owner) {
                &mut result.possible
            } else {
                &mut result.retained
            };
            bucket.insert(name);
        }
        if closures.iter().any(|(&w, info)| {
            (owner == w || (info.ancestors.contains(owner) && !shadows(&direct_sets, w, name)))
                && interfaces.iter().any(|req| {
                    req.contains(sig)
                        && (info.opaque_embed || req.iter().all(|m| info.effective.contains(m)))
                })
        }) {
            result.possible.insert(name);
        }
        if sort_member(sig) {
            if sort.retained.contains(owner) {
                result.retained.insert(name);
            } else if sort_possible(owner)
                || closures.iter().any(|(&w, info)| {
                    info.ancestors.contains(owner)
                        && !shadows(&direct_sets, w, name)
                        && (sort.retained.contains(w) || sort_possible(w))
                })
            {
                result.possible.insert(name);
            }
        }
    }
    result
}
