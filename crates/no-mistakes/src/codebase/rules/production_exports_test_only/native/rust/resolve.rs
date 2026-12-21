use super::parse::{ParsedRustFile, RustPathRef};
use super::resolve_index::{build_index, DeclKey, ModIndex, ModKey};
use super::resolve_paths::{
    can_see, collect_module_exports, extend_mod, follow_reexports, is_affected_by_broken_crate,
    is_local_or_ws_path, lookup_scoped, resolve_item_path, resolve_mod_path,
    resolve_platform_exports, ScopedMap,
};
use crate::codebase::dependencies::graph::rust_test_facts::OrdinaryWorkspace;
use crate::codebase::rules::production_exports_test_only::native::NativeContext;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct RustReport {
    pub(super) findings: Vec<(PathBuf, usize, String)>,
    pub(super) unanalyzable: Vec<(PathBuf, usize, String)>,
}

#[derive(Default)]
struct ConsumerSets {
    prod: HashSet<DeclKey>,
    test: HashSet<DeclKey>,
    same_file: HashSet<DeclKey>,
}

pub(super) fn analyze(
    ctx: &NativeContext<'_>,
    ws: &OrdinaryWorkspace,
    parsed: &BTreeMap<PathBuf, ParsedRustFile>,
    initial_broken: &BTreeSet<PathBuf>,
) -> RustReport {
    let mut idx = build_index(ctx, ws, parsed, initial_broken);
    let platform = resolve_platform_exports(ctx, &idx);
    let mut sets = ConsumerSets::default();
    for (file, pf) in parsed {
        let Some((base_mod, file_cfg_test)) = idx.file_mod.get(file).cloned() else {
            continue;
        };
        let file_is_test = ctx.options.test(file) || file_cfg_test;
        sets.collect_file(ws, &mut idx, file, pf, &base_mod, file_is_test);
    }
    let mut report = RustReport {
        findings: Vec::new(),
        unanalyzable: idx.unanalyzable,
    };
    for (key, (file, decl)) in &idx.decls {
        if !ctx.options.production(file)
            || !ctx.filter.is_match(file)
            || platform.contains(key)
            || (ctx.options.ignore_exports_used_in_file && sets.same_file.contains(key))
            || sets.prod.contains(key)
            || is_affected_by_broken_crate(key, &decl.vis, ws, &idx.broken_crates)
        {
            continue;
        }
        if sets.test.contains(key) {
            report.findings.push((file.clone(), decl.line, decl.name.clone()));
        }
    }
    report
}

impl ConsumerSets {
    fn collect_file(
        &mut self,
        ws: &OrdinaryWorkspace,
        idx: &mut ModIndex,
        file: &Path,
        pf: &ParsedRustFile,
        base_mod: &ModKey,
        file_is_test: bool,
    ) {
        let mut prod_aliases: ScopedMap<DeclKey> = HashMap::new();
        let mut test_aliases: ScopedMap<DeclKey> = HashMap::new();
        let mut prod_mod_aliases: ScopedMap<ModKey> = HashMap::new();
        let mut test_mod_aliases: ScopedMap<ModKey> = HashMap::new();

        for u in pf.uses.iter().filter(|u| !u.is_reexport) {
            let is_test = file_is_test || u.in_cfg_test;
            let cur_mod = extend_mod(base_mod, &u.mod_path);
            if u.is_glob {
                if let Some(target_mod) = resolve_mod_path(&cur_mod, &u.segments, ws, idx) {
                    for (spelling, decl_key) in collect_module_exports(&target_mod, idx) {
                        let used = pf.ident_refs.iter().any(|r| {
                            r.mod_path == u.mod_path
                                && r.scope.starts_with(&u.scope)
                                && r.name == spelling
                                && (file_is_test || r.in_cfg_test) == is_test
                        });
                        if used {
                            self.record(&decl_key, &cur_mod, file, is_test, idx);
                        }
                    }
                } else if !is_test && is_local_or_ws_path(&cur_mod, &u.segments, ws) {
                    idx.unanalyzable.push((
                        file.to_path_buf(),
                        u.line,
                        format!("unresolved Rust glob import `{}::*`", u.segments.join("::")),
                    ));
                    idx.broken_crates.insert(base_mod.crate_dir.clone());
                }
                continue;
            }
            let local = u
                .alias
                .clone()
                .or_else(|| u.segments.last().cloned())
                .unwrap_or_default();
            let scope_key = (u.mod_path.clone(), u.scope.clone(), local);
            if let Some(decl_key) = resolve_item_path(&cur_mod, &u.segments, ws, idx) {
                self.record(&decl_key, &cur_mod, file, is_test, idx);
                let map = if is_test { &mut test_aliases } else { &mut prod_aliases };
                map.insert(scope_key, decl_key);
            } else if let Some(target_mod) = resolve_mod_path(&cur_mod, &u.segments, ws, idx) {
                let map = if is_test { &mut test_mod_aliases } else { &mut prod_mod_aliases };
                map.insert(scope_key, target_mod);
            }
        }

        for pref in &pf.path_refs {
            let is_test = file_is_test || pref.in_cfg_test;
            let cur_mod = extend_mod(base_mod, &pref.mod_path);
            let mod_aliases = if is_test { &test_mod_aliases } else { &prod_mod_aliases };
            if let Some(decl_key) = resolve_qualified_ref(&cur_mod, pref, mod_aliases, ws, idx) {
                self.record(&decl_key, &cur_mod, file, is_test, idx);
            }
        }

        for iref in &pf.ident_refs {
            let is_test = file_is_test || iref.in_cfg_test;
            let cur_mod = extend_mod(base_mod, &iref.mod_path);
            let key = DeclKey { module: cur_mod.clone(), name: iref.name.clone() };
            if idx.decls.contains_key(&key) {
                if is_test { self.test.insert(key); } else { self.same_file.insert(key); }
                continue;
            }
            let aliases = if is_test { &test_aliases } else { &prod_aliases };
            if let Some(decl_key) = lookup_scoped(aliases, &iref.mod_path, &iref.scope, &iref.name) {
                self.record(decl_key, &cur_mod, file, is_test, idx);
            }
        }
    }

    /// A non-test reference from the declaration's own file is a same-file use, even across modules.
    fn record(
        &mut self,
        decl_key: &DeclKey,
        consumer_mod: &ModKey,
        consumer_file: &Path,
        is_test: bool,
        idx: &ModIndex,
    ) {
        let Some((decl_file, decl)) = idx.decls.get(decl_key) else { return };
        if !can_see(consumer_mod, &decl_key.module, &decl.vis) {
            return;
        }
        let set = match (is_test, decl_file == consumer_file) {
            (true, _) => &mut self.test,
            (false, true) => &mut self.same_file,
            (false, false) => &mut self.prod,
        };
        set.insert(decl_key.clone());
    }
}

fn resolve_qualified_ref(
    cur: &ModKey,
    pref: &RustPathRef,
    mod_aliases: &ScopedMap<ModKey>,
    ws: &OrdinaryWorkspace,
    idx: &ModIndex,
) -> Option<DeclKey> {
    if let Some(first) = pref.segments.first() {
        if let Some(aliased) = lookup_scoped(mod_aliases, &pref.mod_path, &pref.scope, first) {
            let rest = &pref.segments[1..];
            for split in [rest.len(), rest.len().saturating_sub(1)] {
                if split == 0 { continue; }
                let mut target = aliased.clone();
                target.mod_path.extend(rest[..split - 1].iter().cloned());
                let key = DeclKey { module: target, name: rest[split - 1].clone() };
                if let Some(found) = follow_reexports(key, idx) {
                    return Some(found);
                }
            }
        }
    }
    let mut expanded = pref.segments.clone();
    for len in [expanded.len(), expanded.len().saturating_sub(1)] {
        if len < 2 { continue; }
        expanded.truncate(len);
        if let Some(found) = resolve_item_path(cur, &expanded, ws, idx) {
            return Some(found);
        }
    }
    None
}
