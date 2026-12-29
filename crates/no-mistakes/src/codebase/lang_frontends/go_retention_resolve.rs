//! Resolve same- and cross-package Go sort.Sort call targets.
use super::super::facts::{LangFactMap, LangFileFacts};
use super::retention_sort::{is_exported, is_test_go, sort_member, SortArg};
use super::Types;
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Default)]
pub(super) struct SortOutcome<'a> {
    pub retained: BTreeSet<&'a str>,
    pub possible: BTreeSet<&'a str>,
    pub unresolved_same_pkg: bool,
    pub unresolved_cross_pkg: bool,
}

fn match_import<'a>(
    facts: &'a LangFactMap,
    caller: &LangFileFacts,
    module: &str,
    pkg_name: &str,
    alias_needed: Option<&str>,
) -> Option<bool> {
    let names = caller.go_names.as_deref()?;
    let mut matched = false;
    let mut unique = true;
    for (import_path, aliases) in &names.go_import_aliases {
        let alias_ok = match alias_needed {
            Some(want) => {
                aliases.contains(&Some(want.to_owned()))
                    || (aliases.contains(&None) && pkg_name == want)
            }
            None => aliases.contains(&Some(".".to_owned())),
        };
        if !alias_ok {
            continue;
        }
        let mods = facts.go_modules(&caller.path, import_path);
        if mods.contains(&module) {
            matched = true;
            unique &= mods.len() == 1 && !facts.suffix_modules.contains(mods[0]);
        }
    }
    matched.then_some(unique)
}

fn sortable_in_files<'a>(files: impl IntoIterator<Item = &'a Types>, ty_name: &str) -> bool {
    let mut count = 0usize;
    let mut embedded = false;
    for types in files {
        count += types
            .methods
            .iter()
            .filter(|(owner, sig)| owner == ty_name && sort_member(sig))
            .count();
        embedded |= types.embeds.iter().any(|(owner, _)| owner == ty_name);
    }
    count == 3 || embedded
}

fn other_qualified_sortable(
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
            if alias_ok && sortable_in_files(types, ty_name) {
                return true;
            }
        }
    }
    false
}

fn local_sortable(facts: &LangFactMap, caller: &LangFileFacts, pkg: &str, ty_name: &str) -> bool {
    let types = facts
        .files
        .iter()
        .filter(|(p, _)| p.parent() == caller.path.parent() && !is_test_go(p))
        .filter_map(|(_, f)| f.go_types.as_deref())
        .filter(|t| t.package == pkg);
    sortable_in_files(types, ty_name)
}

fn try_record<'a>(
    out: &mut SortOutcome<'a>,
    ty: &str,
    unique: bool,
    direct: &BTreeSet<&'a str>,
    effective: &BTreeSet<&'a str>,
) -> bool {
    if unique {
        if let Some(&k) = direct.get(ty) {
            out.retained.insert(k);
            return true;
        }
    }
    if let Some(&k) = effective.get(ty) {
        out.possible.insert(k);
        return true;
    }
    false
}

pub(super) fn resolve_sort_calls<'a>(
    facts: &'a LangFactMap,
    target_path: &Path,
    target_pkg: &str,
    direct: &BTreeSet<&'a str>,
    effective: &BTreeSet<&'a str>,
) -> SortOutcome<'a> {
    let mut out = SortOutcome::default();
    let target_mod = facts
        .files
        .get(target_path)
        .and_then(|f| f.module.as_deref());
    for (p, file) in &facts.files {
        if is_test_go(p) {
            continue;
        }
        let Some(types) = file
            .go_types
            .as_deref()
            .filter(|t| !t.sort_calls.is_empty())
        else {
            continue;
        };
        let same_pkg = p.parent() == target_path.parent() && types.package == target_pkg;
        for call in &types.sort_calls {
            match (same_pkg, call) {
                (true, SortArg::Local(ty)) => {
                    if !try_record(&mut out, ty, true, direct, effective) {
                        out.unresolved_same_pkg = true;
                    }
                }
                (true, SortArg::Qualified(pkg, ty)) => {
                    if !other_qualified_sortable(facts, file, pkg, ty) {
                        out.unresolved_same_pkg = true;
                    }
                }
                (true, SortArg::Unresolved) => out.unresolved_same_pkg = true,
                (false, SortArg::Qualified(pkg, ty)) => {
                    let matched = target_mod
                        .and_then(|tm| match_import(facts, file, tm, target_pkg, Some(pkg)));
                    let hit = matched.is_some_and(|u| {
                        is_exported(ty) && try_record(&mut out, ty, u, direct, effective)
                    }) || (matched.is_none()
                        && other_qualified_sortable(facts, file, pkg, ty));
                    if !hit {
                        out.unresolved_cross_pkg = true;
                    }
                }
                (false, SortArg::Local(ty)) => {
                    let dot =
                        target_mod.and_then(|tm| match_import(facts, file, tm, target_pkg, None));
                    let hit = dot
                        .filter(|_| is_exported(ty))
                        .is_some_and(|u| try_record(&mut out, ty, u, direct, effective));
                    if !hit && !local_sortable(facts, file, &types.package, ty) {
                        out.unresolved_cross_pkg = true;
                    }
                }
                (false, SortArg::Unresolved) => out.unresolved_cross_pkg = true,
            }
        }
    }
    out
}
