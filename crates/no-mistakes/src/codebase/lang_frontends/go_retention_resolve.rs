//! Resolve same- and cross-package Go sort.Sort call targets.
use super::super::facts::{LangFactMap, LangFileFacts};
use super::retention_embed::{
    build_pkg_map, collect_cross_pkg_embeds, is_decided_sortable, PkgMap,
};
use super::retention_sort::{is_exported, is_test_go, match_import, SortArg};
use super::Types;
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Default)]
pub(super) struct SortOutcome<'a> {
    pub retained: BTreeSet<&'a str>,
    pub possible: BTreeSet<&'a str>,
    pub embedded_cross_pkg: BTreeSet<&'a str>,
    pub interface_names: BTreeSet<&'a str>,
    pub incomplete: BTreeSet<&'a Path>,
    pub unresolved_same_pkg: bool,
    pub unresolved_cross_pkg: bool,
}

pub(super) struct TargetSortSets<'a> {
    pub direct: &'a BTreeSet<&'a str>,
    pub decided: &'a BTreeSet<&'a str>,
    pub opaque: &'a BTreeSet<&'a str>,
}

fn other_qualified_decided(
    facts: &LangFactMap,
    caller: &LangFileFacts,
    pkg_ident: &str,
    ty_name: &str,
) -> bool {
    let Some(names) = caller.go_names.as_deref() else {
        return false;
    };
    for (import_path, aliases) in &names.go_import_aliases {
        for module in facts.go_modules(&caller.path, import_path) {
            let Some(paths) = facts.files_by_module.get(module) else {
                continue;
            };
            let types: Vec<&Types> = paths
                .iter()
                .filter(|p| !is_test_go(p))
                .filter_map(|p| facts.files.get(p)?.go_types.as_deref())
                .collect();
            let pkg = types.first().map(|t| t.package.as_str());
            let alias_ok = aliases.contains(&Some(pkg_ident.to_owned()))
                || (aliases.contains(&None) && pkg == Some(pkg_ident));
            if alias_ok && is_decided_sortable(&types, &[], ty_name) {
                return true;
            }
        }
    }
    false
}

fn local_decided(
    by_pkg: &PkgMap<'_>,
    caller: &LangFileFacts,
    pkg: &str,
    ty_name: &str,
    caller_is_test: bool,
) -> bool {
    by_pkg
        .get(&(caller.path.parent(), pkg))
        .is_some_and(|(prod, test)| {
            is_decided_sortable(prod, if caller_is_test { test } else { &[] }, ty_name)
        })
}

fn try_record<'a>(
    out: &mut SortOutcome<'a>,
    ty: &str,
    unique: bool,
    sets: &TargetSortSets<'a>,
) -> bool {
    if unique {
        if let Some(&k) = sets.direct.get(ty) {
            out.retained.insert(k);
            return true;
        }
    }
    if let Some(&k) = sets.decided.get(ty) {
        out.possible.insert(k);
        return true;
    }
    if let Some(&k) = sets.opaque.get(ty) {
        out.possible.insert(k);
    }
    false
}

struct ResolveCtx<'a, 'b> {
    facts: &'a LangFactMap,
    by_pkg: &'b PkgMap<'a>,
    target_mod: Option<&'a str>,
    target_pkg: &'b str,
    prod_sets: &'b TargetSortSets<'a>,
    test_sets: &'b TargetSortSets<'a>,
}

impl<'a> ResolveCtx<'a, '_> {
    fn resolve(
        &self,
        file: &'a LangFileFacts,
        pkg_name: &str,
        same_pkg: bool,
        is_test: bool,
        call: &SortArg,
        out: &mut SortOutcome<'a>,
    ) {
        let match_target = |alias| {
            self.target_mod
                .and_then(|tm| match_import(self.facts, file, tm, self.target_pkg, alias))
        };
        match (same_pkg, call) {
            (true, SortArg::Local(ty)) => {
                let sets = if is_test {
                    self.test_sets
                } else {
                    self.prod_sets
                };
                if !try_record(out, ty, true, sets) {
                    out.unresolved_same_pkg = true;
                }
            }
            (true, SortArg::Qualified(pkg, ty)) => {
                if !other_qualified_decided(self.facts, file, pkg, ty) {
                    out.unresolved_same_pkg = true;
                }
            }
            (true, SortArg::Unresolved) => out.unresolved_same_pkg = true,
            (false, SortArg::Qualified(pkg, ty)) => {
                let matched = match_target(Some(pkg));
                let hit = matched
                    .is_some_and(|u| is_exported(ty) && try_record(out, ty, u, self.prod_sets))
                    || (matched.is_none() && other_qualified_decided(self.facts, file, pkg, ty));
                if !hit {
                    out.unresolved_cross_pkg = true;
                }
            }
            (false, SortArg::Local(ty)) => {
                let hit = match_target(None)
                    .filter(|_| is_exported(ty))
                    .is_some_and(|u| try_record(out, ty, u, self.prod_sets));
                if !hit && !local_decided(self.by_pkg, file, pkg_name, ty, is_test) {
                    out.unresolved_cross_pkg = true;
                }
            }
            (false, SortArg::Unresolved) => out.unresolved_cross_pkg = true,
        }
    }
}

pub(super) fn resolve_sort_calls<'a>(
    facts: &'a LangFactMap,
    target_path: &Path,
    target_pkg: &str,
    prod_sets: &TargetSortSets<'a>,
    test_sets: &TargetSortSets<'a>,
) -> SortOutcome<'a> {
    let by_pkg = build_pkg_map(facts);
    let mut out = SortOutcome::default();
    let consumers = collect_cross_pkg_embeds(facts, target_path, target_pkg, &mut out);
    let target_mod = facts
        .files
        .get(target_path)
        .and_then(|f| f.module.as_deref());
    let ctx = ResolveCtx {
        facts,
        by_pkg: &by_pkg,
        target_mod,
        target_pkg,
        prod_sets,
        test_sets,
    };
    for (p, file) in &facts.files {
        let Some(types) = file
            .go_types
            .as_deref()
            .filter(|t| !t.sort_calls.is_empty())
        else {
            continue;
        };
        let is_test = is_test_go(p);
        if is_test && !consumers.contains(&p.parent()) {
            continue;
        }
        let same_pkg = p.parent() == target_path.parent() && types.package == target_pkg;
        for call in &types.sort_calls {
            ctx.resolve(file, &types.package, same_pkg, is_test, call, &mut out);
        }
    }
    out
}
