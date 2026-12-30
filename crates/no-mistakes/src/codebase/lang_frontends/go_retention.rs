//! Index the standard sort contract and local interface implementations.
//! Reuse the same normalized signatures as the Go interface graph.
use super::super::facts::LangFactMap;
use super::retention_embed::build_pkg_index;
use super::retention_resolve::{resolve_sort_calls, SortOutcome, TargetSortSets};
use super::retention_sort::{is_exported, is_test_go, sort_member};
use super::{Method, Types};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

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
    pub incomplete: Vec<PathBuf>,
    pub retained: BTreeSet<&'a str>,
    pub possible: BTreeSet<&'a str>,
}

struct MethodCtx<'a> {
    direct_sets: &'a BTreeMap<&'a str, BTreeSet<&'a Method>>,
    sort_direct_sets: &'a BTreeMap<&'a str, BTreeSet<&'a Method>>,
    generic_owners: &'a BTreeSet<&'a str>,
    closures: &'a BTreeMap<&'a str, Closure<'a>>,
    sort_closures: &'a BTreeMap<&'a str, Closure<'a>>,
    opaque: &'a BTreeSet<&'a str>,
    required: &'a BTreeSet<&'a str>,
    interfaces: &'a [&'a [Method]],
    effective_sortable: &'a BTreeSet<&'a str>,
    same_pkg_effective_sortable: &'a BTreeSet<&'a str>,
    sort: &'a SortOutcome<'a>,
}

impl MethodCtx<'_> {
    fn sort_possible(&self, owner: &str) -> bool {
        self.sort.possible.contains(owner)
            || (self.same_pkg_effective_sortable.contains(owner) && self.sort.unresolved_same_pkg)
            || (self.effective_sortable.contains(owner)
                && self.sort.unresolved_cross_pkg
                && is_exported(owner))
            || (self.sort.unresolved_cross_pkg && self.sort.embedded_cross_pkg.contains(owner))
    }

    fn closure_matches_interface(&self, owner: &str, name: &str, sig: &Method) -> bool {
        self.closures.iter().any(|(&w, info)| {
            (owner == w || (info.ancestors.contains(owner) && !shadows(self.direct_sets, w, name)))
                && self.interfaces.iter().any(|req| {
                    req.contains(sig)
                        && (info.opaque_embed
                            || self.generic_owners.contains(w)
                            || req.iter().all(|m| info.effective.contains(m)))
                })
        })
    }

    fn classify<'a>(&self, owner: &str, sig: &'a Method, out: &mut Contracts<'a>) {
        let name = sig.name.as_str();
        if self.opaque.contains(name)
            || (self.generic_owners.contains(owner) && self.required.contains(name))
            || self.sort.interface_names.contains(name)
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
                || self.sort_closures.iter().any(|(&w, info)| {
                    info.ancestors.contains(owner)
                        && !shadows(self.sort_direct_sets, w, name)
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
    let (mut package, mut same_pkg_tests): (Vec<&Types>, Vec<&Types>) = (Vec::new(), Vec::new());
    for (p, f) in &facts.files {
        if p.parent() != path.parent() {
            continue;
        }
        let Some(t) = f
            .go_types
            .as_deref()
            .filter(|t| t.package == target.package)
        else {
            continue;
        };
        if is_test_go(p) {
            same_pkg_tests.push(t);
        } else {
            package.push(t);
        }
    }
    let prod = build_pkg_index(&package);
    let with_tests = (!same_pkg_tests.is_empty()).then(|| {
        let mut all = package.clone();
        all.extend(same_pkg_tests);
        build_pkg_index(&all)
    });
    let test_index = with_tests.as_ref().unwrap_or(&prod);
    let opaque: BTreeSet<&str> = package
        .iter()
        .flat_map(|t| t.opaque_requirements.iter().map(String::as_str))
        .collect();
    let required: BTreeSet<&str> = package
        .iter()
        .flat_map(|t| &t.interfaces)
        .flat_map(|(_, methods)| methods.iter().map(|m| m.name.as_str()))
        .collect();
    let prod_sets = TargetSortSets {
        direct: &prod.sort_sets.direct,
        decided: &prod.sort_sets.decided,
        opaque: &prod.sort_sets.opaque,
    };
    let test_sets = TargetSortSets {
        direct: &test_index.sort_sets.direct,
        decided: &test_index.sort_sets.decided,
        opaque: &test_index.sort_sets.opaque,
    };
    let sort = resolve_sort_calls(facts, path, &target.package, &prod_sets, &test_sets);
    for name in &target.opaque_methods {
        if opaque.contains(name.as_str())
            || required.contains(name.as_str())
            || sort.interface_names.contains(name.as_str())
        {
            result.possible.insert(name);
        }
    }
    let interfaces: Vec<&[Method]> = package
        .iter()
        .flat_map(|t| t.interfaces.iter().map(|(_, req)| req.as_slice()))
        .collect();
    let ctx = MethodCtx {
        direct_sets: &prod.direct_sets,
        sort_direct_sets: &test_index.direct_sets,
        generic_owners: &prod.generic_owners,
        closures: &prod.closures,
        sort_closures: &test_index.closures,
        opaque: &opaque,
        required: &required,
        interfaces: &interfaces,
        effective_sortable: &prod.sort_sets.effective,
        same_pkg_effective_sortable: &test_index.sort_sets.effective,
        sort: &sort,
    };
    for (owner, sig) in &target.methods {
        ctx.classify(owner.as_str(), sig, &mut result);
    }
    result.incomplete = sort.incomplete.into_iter().map(Path::to_owned).collect();
    result
}
