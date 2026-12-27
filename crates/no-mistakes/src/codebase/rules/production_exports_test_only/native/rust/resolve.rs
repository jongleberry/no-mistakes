use super::parse::{ParsedRustFile, RustPathRef};
use super::parse_bindings::RustNs;
use super::resolve_index::{build_index, DeclKey, ModIndex, ModKey};
use super::resolve_paths::{extend_mod, follow_reexports_all, resolve_item_path_all, resolve_platform_exports};
use super::resolve_reexports::descend_modules;
use super::resolve_report::{findings, Consumed};
use super::resolve_scope::{FileScopes, IdentResolution};
use super::resolve_vis::{can_see, visible_module};
use crate::codebase::dependencies::graph::rust_test_facts::OrdinaryWorkspace;
use crate::codebase::rules::production_exports_test_only::native::NativeContext;
use std::collections::{BTreeMap, BTreeSet, HashSet};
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
        for (base_mod, file_cfg_test, _) in idx.file_mod.get(file).cloned().unwrap_or_default() {
            let file_is_test = ctx.options.test(file) || file_cfg_test;
            sets.collect_file(ws, &mut idx, file, pf, &base_mod, file_is_test);
        }
    }
    let mut seen = HashSet::new();
    let unanalyzable = idx.unanalyzable.iter().filter(|u| seen.insert((*u).clone())).cloned().collect();
    let mut report = RustReport { findings: Vec::new(), unanalyzable };
    let consumed = Consumed { platform: &platform, prod: &sets.prod, test: &sets.test, same_file: &sets.same_file };
    report.findings = findings(ctx, ws, &idx, &consumed);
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
        let scopes = FileScopes::build(ws, idx, file, pf, base_mod, file_is_test, |dk, cur, is_test, idx| {
            self.record(dk, cur, file, is_test, idx);
        });

        for pref in &pf.path_refs {
            let is_test = file_is_test || pref.in_cfg_test;
            let cur_mod = extend_mod(base_mod, &pref.mod_path);
            for decl_key in resolve_qualified_ref(&cur_mod, pref, &scopes, is_test, ws, idx) {
                self.record(&decl_key, &cur_mod, file, is_test, idx);
            }
        }

        for iref in &pf.ident_refs {
            let is_test = file_is_test || iref.in_cfg_test;
            let cur_mod = extend_mod(base_mod, &iref.mod_path);
            for resolved in scopes.resolve_ident(iref, &cur_mod, is_test, idx) {
                match resolved {
                    IdentResolution::SameModuleDecl(key) => {
                        if is_test { self.test.insert(key); } else { self.same_file.insert(key); }
                    }
                    IdentResolution::ImportedDecl(decl_key) => {
                        self.record(&decl_key, &cur_mod, file, is_test, idx);
                    }
                }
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
    scopes: &FileScopes,
    is_test: bool,
    ws: &OrdinaryWorkspace,
    idx: &ModIndex,
) -> Vec<DeclKey> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    if let Some(first) = pref.segments.first() {
        let (targets, blocked) = module_bindings(scopes, pref, first, is_test, cur, idx);
        let rest = &pref.segments[1..];
        for aliased in &targets {
            for split in [rest.len(), rest.len().saturating_sub(1)] {
                if split == 0 { continue; }
                let mut target = aliased.clone();
                target.mod_path.extend(rest[..split - 1].iter().cloned());
                for (module, _) in descend_modules(target, idx) {
                    let key = DeclKey { module, name: rest[split - 1].clone() };
                    for (found, _) in follow_reexports_all(key, idx) {
                        if seen.insert(found.clone()) { out.push(found); }
                    }
                }
            }
        }
        if blocked { return out; }
    }
    let mut expanded = pref.segments.clone();
    for len in [expanded.len(), expanded.len().saturating_sub(1)] {
        if len < 2 { continue; }
        expanded.truncate(len);
        for (found, _) in resolve_item_path_all(cur, &expanded, ws, idx) {
            if seen.insert(found.clone()) { out.push(found); }
        }
        if !out.is_empty() { return out; }
    }
    out
}

/// Look up a qualified prefix in lexical order, expanding globs on demand.
fn module_bindings(
    scopes: &FileScopes,
    pref: &RustPathRef,
    name: &str,
    is_test: bool,
    cur: &ModKey,
    idx: &ModIndex,
) -> (Vec<ModKey>, bool) {
    let mut targets = Vec::new();
    for len in (0..=pref.scope.len()).rev() {
        let scope = pref.scope[..len].to_vec();
        let key = (pref.mod_path.clone(), scope.clone(), name.to_owned());
        let type_key = (key.0.clone(), scope.clone(), key.2.clone(), RustNs::TYPE);
        let mut shadowed = false;
        for (test, aliases, explicit) in [
            (true, &scopes.test_mod_aliases, &scopes.test_explicit),
            (false, &scopes.prod_mod_aliases, &scopes.prod_explicit),
        ] {
            if test && !is_test { continue; }
            if let Some(modules) = aliases.get(&key) { targets.extend_from_slice(modules); }
            shadowed |= explicit.get(&type_key).is_some_and(|bindings| bindings.iter().any(|b| !b.is_cfg_gated));
            if shadowed { break; }
        }
        let external = if is_test { &scopes.external_uses } else { &scopes.prod_external_uses };
        if shadowed || external.get(&key) == Some(&true) {
            let physical = len == 0 && idx.known_mods.contains(&extend_mod(cur, std::slice::from_ref(&key.2)));
            return (targets, !physical);
        }
        if let Some(globs) = scopes.module_globs.get(&(pref.mod_path.clone(), scope)) {
            // An unknown external re-export can be a value. Only a definite module wins.
            for test in [true, false] {
                if test && !is_test { continue; }
                let mut definite_module = false;
                for (_, cfg, module) in globs.iter().filter(|(t, ..)| *t == test) {
                    if let Some(exports) = idx.exports_cache.get(module) {
                        shadowed |= !cfg && exports.shadows_module(name, cur, idx);
                    }
                    let child = extend_mod(module, std::slice::from_ref(&key.2));
                    for (candidate, path_cfg) in descend_modules(child, idx) {
                        if !visible_module(cur, &candidate, idx) { continue; }
                        definite_module |= !cfg && !path_cfg;
                        targets.push(candidate);
                    }
                }
                if definite_module || (!test && shadowed) { return (targets, true); }
            }
        }
    }
    (targets, false)
}
