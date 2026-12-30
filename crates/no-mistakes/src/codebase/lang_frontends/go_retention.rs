//! Index the standard sort contract and local interface implementations.
//! Reuse the same normalized signatures as the Go interface graph.
use super::super::facts::LangFactMap;
use super::retention_embed::{build_closures, build_sort_sets};
use super::retention_resolve::{resolve_sort_calls, SortOutcome, TargetSortSets};
use super::retention_sort::{is_exported, is_test_go, sort_member};
use super::{EmbedTarget, Method, Types};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) struct Closure<'a> {
    pub ancestors: BTreeSet<&'a str>,
    pub effective: BTreeSet<&'a Method>,
    pub opaque_embed: bool,
}

fn shadows<'a>(direct: &BTreeMap<&'a str, BTreeSet<&'a Method>>, owner: &str, name: &str) -> bool {
    direct
        .get(owner)
        .is_some_and(|set| set.iter().any(|m| m.name == name))
}

#[derive(Default)]
pub(crate) struct Contracts<'a> {
    pub retained: BTreeSet<&'a str>,
    pub possible: BTreeSet<&'a str>,
}

struct MethodCtx<'a> {
    direct_sets: &'a BTreeMap<&'a str, BTreeSet<&'a Method>>,
    generic_owners: &'a BTreeSet<&'a str>,
    closures: &'a BTreeMap<&'a str, Closure<'a>>,
    opaque: &'a BTreeSet<&'a str>,
    required: &'a BTreeSet<&'a str>,
    interfaces: &'a [&'a [Method]],
    effective_sortable: &'a BTreeSet<&'a str>,
    sort: &'a SortOutcome<'a>,
}

impl MethodCtx<'_> {
    fn sort_possible(&self, owner: &str) -> bool {
        self.sort.possible.contains(owner)
            || (self.effective_sortable.contains(owner)
                && (self.sort.unresolved_same_pkg
                    || (self.sort.unresolved_cross_pkg && is_exported(owner))))
            || (self.sort.unresolved_cross_pkg && self.sort.embedded_cross_pkg.contains(owner))
    }

    fn closure_matches_interface(&self, owner: &str, name: &str, sig: &Method) -> bool {
        self.closures.iter().any(|(&w, info)| {
            (owner == w || (info.ancestors.contains(owner) && !shadows(self.direct_sets, w, name)))
                && (self.sort.cross_pkg_interface_methods.contains(&(w, name))
                    || self.interfaces.iter().any(|req| {
                        req.contains(sig)
                            && (info.opaque_embed
                                || self.generic_owners.contains(w)
                                || req.iter().all(|m| info.effective.contains(m)))
                    }))
        })
    }

    fn classify<'a>(&self, owner: &str, sig: &'a Method, out: &mut Contracts<'a>) {
        let name = sig.name.as_str();
        if self.opaque.contains(name)
            || (self.generic_owners.contains(owner) && self.required.contains(name))
            || self
                .sort
                .cross_pkg_interface_methods
                .contains(&(owner, name))
        {
            out.possible.insert(name);
        }
        if self.direct_sets.get(owner).is_some_and(|set| {
            self.interfaces
                .iter()
                .any(|req| req.contains(sig) && req.iter().all(|m| set.contains(m)))
        }) {
            let bucket = if self.generic_owners.contains(owner) {
                &mut out.possible
            } else {
                &mut out.retained
            };
            bucket.insert(name);
        }
        if self.closure_matches_interface(owner, name, sig) {
            out.possible.insert(name);
        }
        if sort_member(sig) {
            if self.sort.retained.contains(owner) {
                out.retained.insert(name);
            } else if self.sort_possible(owner)
                || self.closures.iter().any(|(&w, info)| {
                    info.ancestors.contains(owner)
                        && !shadows(self.direct_sets, w, name)
                        && (self.sort.retained.contains(w) || self.sort_possible(w))
                })
            {
                out.possible.insert(name);
            }
        }
    }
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
    let mut embeds = BTreeMap::<&str, Vec<&EmbedTarget>>::new();
    for t in &package {
        concrete_types.extend(t.concrete.iter().map(String::as_str));
        generic_owners.extend(t.generic_owners.iter().map(String::as_str));
        for (owner, sig) in &t.methods {
            direct_sets.entry(owner.as_str()).or_default().insert(sig);
        }
        for (owner, embedded) in &t.embeds {
            embeds.entry(owner.as_str()).or_default().push(embedded);
        }
    }
    let opaque: BTreeSet<&str> = package
        .iter()
        .flat_map(|t| t.opaque_requirements.iter().map(String::as_str))
        .collect();
    let required: BTreeSet<&str> = package
        .iter()
        .flat_map(|t| &t.interfaces)
        .flat_map(|(_, methods)| methods.iter().map(|m| m.name.as_str()))
        .collect();
    let closures = build_closures(&direct_sets, &embeds, &concrete_types, &generic_owners);
    let sort_sets = build_sort_sets(&direct_sets, &generic_owners, &closures);
    let sort = resolve_sort_calls(
        facts,
        path,
        &target.package,
        TargetSortSets {
            direct: &sort_sets.direct,
            decided: &sort_sets.decided,
            opaque: &sort_sets.opaque,
        },
    );
    for name in &target.opaque_methods {
        if opaque.contains(name.as_str())
            || required.contains(name.as_str())
            || sort
                .cross_pkg_interface_methods
                .iter()
                .any(|(_, m)| *m == name.as_str())
        {
            result.possible.insert(name);
        }
    }
    let interfaces: Vec<&[Method]> = package
        .iter()
        .flat_map(|t| t.interfaces.iter().map(|(_, req)| req.as_slice()))
        .collect();
    let ctx = MethodCtx {
        direct_sets: &direct_sets,
        generic_owners: &generic_owners,
        closures: &closures,
        opaque: &opaque,
        required: &required,
        interfaces: &interfaces,
        effective_sortable: &sort_sets.effective,
        sort: &sort,
    };
    for (owner, sig) in &target.methods {
        ctx.classify(owner.as_str(), sig, &mut result);
    }
    result
}
