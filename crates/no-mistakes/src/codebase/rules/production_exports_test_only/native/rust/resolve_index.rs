use super::parse::{ParsedRustFile, RustDecl, RustVisibility};
use super::resolve_exports::ModuleExports;
use super::resolve_index_decls::{index_declarations, resolve_mod_file};
use super::resolve_paths::extend_mod;
use super::resolve_reexports::index_reexports;
use crate::codebase::dependencies::graph::rust_test_facts::OrdinaryWorkspace;
use crate::codebase::rules::production_exports_test_only::native::NativeContext;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct ModKey {
    pub(super) crate_dir: PathBuf,
    /// Cargo target within the package: empty for the library, the root file path otherwise.
    pub(super) target: String,
    pub(super) mod_path: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct DeclKey {
    pub(super) module: ModKey,
    pub(super) name: String,
}

pub(super) struct ModIndex {
    /// One entry per Cargo target that compiles the file: `(mod_key, is_test_mod, is_cfg_mod)`.
    pub(super) file_mod: HashMap<PathBuf, Vec<(ModKey, bool, bool)>>,
    pub(super) unconditional_types: HashSet<DeclKey>,
    pub(super) module_vis: HashMap<ModKey, Vec<RustVisibility>>,
    pub(super) conditional_modules: HashSet<ModKey>,
    pub(super) known_mods: HashSet<ModKey>,
    pub(super) decls: BTreeMap<DeclKey, (PathBuf, RustDecl)>,
    pub(super) decls_by_mod: HashMap<ModKey, Vec<DeclKey>>,
    /// `DeclKey -> Vec<(target_mod, target_name, is_cfg_gated)>`.
    pub(super) reexports: HashMap<DeclKey, Vec<(ModKey, String, bool)>>,
    pub(super) reexports_by_mod: HashMap<ModKey, Vec<DeclKey>>,
    /// `ModKey -> (name -> has_unconditional_external_reexport)`.
    pub(super) external_reexports_by_mod: HashMap<ModKey, HashMap<String, bool>>,
    /// `ModKey -> Vec<(target_mod, is_cfg_gated)>`.
    pub(super) glob_reexports: HashMap<ModKey, Vec<(ModKey, bool)>>,
    pub(super) exports_cache: HashMap<ModKey, ModuleExports>,
    pub(super) unanalyzable: Vec<(PathBuf, usize, String)>,
    pub(super) broken_crates: BTreeSet<PathBuf>,
}

pub(super) fn build_index(
    ctx: &NativeContext<'_>,
    ws: &OrdinaryWorkspace,
    parsed: &BTreeMap<PathBuf, ParsedRustFile>,
    initial_broken: &BTreeSet<PathBuf>,
) -> ModIndex {
    let mut idx = ModIndex {
        file_mod: HashMap::new(),
        unconditional_types: HashSet::new(),
        module_vis: HashMap::new(),
        conditional_modules: HashSet::new(),
        known_mods: HashSet::new(),
        decls: BTreeMap::new(),
        decls_by_mod: HashMap::new(),
        reexports: HashMap::new(),
        reexports_by_mod: HashMap::new(),
        external_reexports_by_mod: HashMap::new(),
        glob_reexports: HashMap::new(),
        exports_cache: HashMap::new(),
        unanalyzable: Vec::new(),
        broken_crates: initial_broken.clone(),
    };
    let mut attached: HashSet<(PathBuf, PathBuf, String)> = HashSet::new();
    let mut queue: VecDeque<(PathBuf, ModKey, bool, bool)> = VecDeque::new();
    for (dir, pkg) in &ws.packages {
        let targets = parsed
            .keys()
            .filter(|p| ws.owner_dir(p) == Some(dir.as_path()) && ws.target_roots.contains(*p));
        for root in pkg.library.iter().chain(targets) {
            let target = if pkg.library.as_ref() == Some(root) {
                String::new()
            } else {
                root.display().to_string()
            };
            if parsed.contains_key(root)
                && attached.insert((root.clone(), dir.clone(), target.clone()))
            {
                let key = ModKey {
                    crate_dir: dir.clone(),
                    target,
                    mod_path: Vec::new(),
                };
                queue.push_back((root.clone(), key, false, false));
            }
        }
    }
    while let Some((file, mk, is_test_mod, is_cfg_mod)) = queue.pop_front() {
        idx.known_mods.insert(mk.clone());
        idx.file_mod
            .entry(file.clone())
            .or_default()
            .push((mk.clone(), is_test_mod, is_cfg_mod));
        let Some(pf) = parsed.get(&file) else {
            continue;
        };
        for md in &pf.mod_decls {
            let child_test = is_test_mod || md.in_cfg_test;
            let child_cfg = is_cfg_mod || md.is_cfg_gated;
            let parent_mk = extend_mod(&mk, &md.parent_mod);
            idx.known_mods.insert(parent_mk.clone());
            if let Some(target) = resolve_mod_file(
                &file,
                mk.mod_path.is_empty(),
                &md.parent_mod,
                &md.name,
                md.path_attr.as_deref(),
                parsed,
            ) {
                let mut child_path = parent_mk.mod_path;
                child_path.push(md.name.clone());
                let child_mk = ModKey {
                    crate_dir: mk.crate_dir.clone(),
                    target: mk.target.clone(),
                    mod_path: child_path,
                };
                if attached.insert((target.clone(), mk.crate_dir.clone(), mk.target.clone())) {
                    queue.push_back((target, child_mk, child_test, child_cfg));
                }
            } else if !child_test && !ctx.options.test(&file) {
                idx.unanalyzable.push((
                    file.clone(),
                    md.line,
                    format!("unresolved Rust module declaration `mod {}`", md.name),
                ));
                idx.broken_crates.insert(mk.crate_dir.clone());
            }
        }
    }
    for file in parsed.keys() {
        if !idx.file_mod.contains_key(file) {
            if let Some(dir) = ws.owner_dir(file) {
                let mk = ModKey {
                    crate_dir: dir.to_path_buf(),
                    target: file.display().to_string(),
                    mod_path: Vec::new(),
                };
                idx.known_mods.insert(mk.clone());
                idx.file_mod.insert(file.clone(), vec![(mk, false, false)]);
            }
        }
    }
    index_declarations(&mut idx, parsed);
    index_reexports(ctx, ws, parsed, &mut idx);
    idx
}
