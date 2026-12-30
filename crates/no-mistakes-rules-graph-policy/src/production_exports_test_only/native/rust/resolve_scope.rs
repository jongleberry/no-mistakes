use super::import_prefixes::ImportPrefixes;
use super::parse::ParsedRustFile;
use super::parse_bindings::RustNs;
use super::resolve_exports::{module_exports, ModuleExports};
use super::resolve_index::{DeclKey, ModIndex, ModKey};
use super::resolve_paths::{extend_mod, resolve_item_path_all};
use super::resolve_reexports::imported_modules;
use no_mistakes_core::codebase::dependencies::graph::rust_test_facts::OrdinaryWorkspace;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Clone)]
pub(super) enum ExplicitBinding {
    Decl(DeclKey),
    ShadowOnly { is_pat_value: bool },
}

#[derive(Clone)]
pub(super) struct ScopedBinding {
    pub(super) binding: ExplicitBinding,
    pub(super) is_cfg_gated: bool,
}

pub(super) enum IdentResolution {
    SameModuleDecl(DeclKey),
    ImportedDecl(DeclKey),
}

type ScopedMap<V> = HashMap<(Vec<String>, Vec<usize>, String), V>;
pub(super) type NsScopedMap =
    HashMap<(Vec<String>, Vec<usize>, String, RustNs), Vec<ScopedBinding>>;
pub(super) type ModuleGlobLevel = Vec<(bool, bool, ModKey)>;
pub(super) type GlobLevel = Vec<(bool, bool, ModuleExports)>;

#[derive(Default)]
pub(super) struct FileScopes {
    pub(super) prod_explicit: NsScopedMap,
    pub(super) test_explicit: NsScopedMap,
    pub(super) prod_external_uses: ScopedMap<super::resolve_modules::External>,
    pub(super) external_uses: ScopedMap<bool>,
    pub(super) unresolved_globs: HashSet<(Vec<String>, Vec<usize>)>,
    pub(super) prod_mod_aliases: ScopedMap<Vec<ModKey>>,
    pub(super) test_mod_aliases: ScopedMap<Vec<ModKey>>,
    pub(super) module_globs: HashMap<(Vec<String>, Vec<usize>), ModuleGlobLevel>,
    pub(super) globs: HashMap<(Vec<String>, Vec<usize>), GlobLevel>,
}

fn push_ns_binding(
    map: &mut NsScopedMap,
    loc: (&[String], &[usize], &str),
    ns: RustNs,
    entry: ScopedBinding,
) {
    for bit in [RustNs::TYPE, RustNs::VALUE] {
        if ns.contains(bit) {
            let key = (loc.0.to_vec(), loc.1.to_vec(), loc.2.to_owned(), bit);
            map.entry(key).or_default().push(entry.clone());
        }
    }
}

impl FileScopes {
    pub(super) fn build(
        ws: &OrdinaryWorkspace,
        idx: &mut ModIndex,
        file: &Path,
        pf: &ParsedRustFile,
        base_mod: &ModKey,
        file_is_test: bool,
        mut on_use: impl FnMut(&DeclKey, &ModKey, bool, &ModIndex),
    ) -> Self {
        let mut scopes = Self::default();
        scopes.record_items(pf, file_is_test);
        let prefixes = ImportPrefixes::new(pf);
        for u in &pf.uses {
            let (segments, conditional) = prefixes.expand(u);
            let is_test = file_is_test || u.in_cfg_test;
            let cur_mod = extend_mod(base_mod, &u.mod_path);
            if u.is_glob {
                let targets = imported_modules(&cur_mod, &segments, ws, idx);
                for (target_mod, path_cfg) in &targets {
                    scopes
                        .module_globs
                        .entry((u.mod_path.clone(), u.scope.clone()))
                        .or_default()
                        .push((is_test, conditional || *path_cfg, target_mod.clone()));
                    let exports = module_exports(target_mod, idx);
                    scopes
                        .globs
                        .entry((u.mod_path.clone(), u.scope.clone()))
                        .or_default()
                        .push((is_test, conditional || *path_cfg, exports));
                }
                if targets.is_empty() {
                    if let Some(exports) =
                        super::enum_glob::resolve(pf, u, &cur_mod, idx, |owner| {
                            on_use(owner, &cur_mod, is_test, idx);
                        })
                    {
                        scopes
                            .globs
                            .entry((u.mod_path.clone(), u.scope.clone()))
                            .or_default()
                            .push((is_test, conditional, exports));
                    } else {
                        scopes.unresolved_glob(u, is_test, &cur_mod, ws, idx, file);
                    }
                }
                continue;
            }
            let local = u
                .alias
                .clone()
                .or_else(|| u.segments.last().cloned())
                .unwrap_or_default();
            let resolved_decls = resolve_item_path_all(&cur_mod, &segments, ws, idx);
            if local == "_" {
                if !u.is_reexport {
                    for (decl_key, _) in &resolved_decls {
                        on_use(decl_key, &cur_mod, is_test, idx);
                    }
                }
                continue;
            }
            let mut resolved_any = false;
            for (decl_key, path_cfg) in resolved_decls {
                resolved_any = true;
                if !u.is_reexport {
                    on_use(&decl_key, &cur_mod, is_test, idx);
                }
                let ns = idx.decls.get(&decl_key).map_or(RustNs::NONE, |(_, d)| d.ns);
                let map = if is_test {
                    &mut scopes.test_explicit
                } else {
                    &mut scopes.prod_explicit
                };
                let entry = ScopedBinding {
                    binding: ExplicitBinding::Decl(decl_key),
                    is_cfg_gated: conditional || path_cfg,
                };
                push_ns_binding(map, (&u.mod_path, &u.scope, &local), ns, entry);
            }
            for (target_mod, path_cfg) in imported_modules(&cur_mod, &segments, ws, idx) {
                resolved_any = true;
                let mod_map = if is_test {
                    &mut scopes.test_mod_aliases
                } else {
                    &mut scopes.prod_mod_aliases
                };
                let list = mod_map
                    .entry((u.mod_path.clone(), u.scope.clone(), local.clone()))
                    .or_default();
                if !list.contains(&target_mod) {
                    list.push(target_mod);
                }
                let map = if is_test {
                    &mut scopes.test_explicit
                } else {
                    &mut scopes.prod_explicit
                };
                let entry = ScopedBinding {
                    binding: ExplicitBinding::ShadowOnly {
                        is_pat_value: false,
                    },
                    is_cfg_gated: conditional || path_cfg,
                };
                push_ns_binding(map, (&u.mod_path, &u.scope, &local), RustNs::TYPE, entry);
            }
            if !resolved_any {
                scopes.record_external(
                    (u.mod_path.clone(), u.scope.clone(), local),
                    is_test,
                    conditional,
                    &segments,
                    u.line,
                );
            }
        }
        scopes
    }

    fn record_items(&mut self, pf: &ParsedRustFile, file_is_test: bool) {
        for b in &pf.item_bindings {
            let map = if file_is_test || b.in_cfg_test {
                &mut self.test_explicit
            } else {
                &mut self.prod_explicit
            };
            let entry = ScopedBinding {
                binding: ExplicitBinding::ShadowOnly {
                    is_pat_value: b.is_pat_value,
                },
                is_cfg_gated: b.is_cfg_gated,
            };
            push_ns_binding(map, (&b.mod_path, &b.scope, &b.name), b.ns, entry);
        }
    }
}
