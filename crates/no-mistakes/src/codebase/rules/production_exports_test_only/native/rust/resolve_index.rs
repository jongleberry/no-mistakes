use super::parse::{ParsedRustFile, RustDecl, RustVisibility};
use super::parse_bindings::RustNs;
use super::resolve_exports::ModuleExports;
use super::resolve_paths::extend_mod;
use super::resolve_reexports::index_reexports;
use crate::codebase::dependencies::graph::rust_test_facts::OrdinaryWorkspace;
use crate::codebase::rules::production_exports_test_only::native::NativeContext;
use crate::codebase::ts_resolver::normalize_path;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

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
            if parsed.contains_key(root) && attached.insert((root.clone(), dir.clone(), target.clone())) {
                let key = ModKey { crate_dir: dir.clone(), target, mod_path: Vec::new() };
                queue.push_back((root.clone(), key, false, false));
            }
        }
    }
    while let Some((file, mk, is_test_mod, is_cfg_mod)) = queue.pop_front() {
        idx.known_mods.insert(mk.clone());
        idx.file_mod.entry(file.clone()).or_default().push((mk.clone(), is_test_mod, is_cfg_mod));
        let Some(pf) = parsed.get(&file) else { continue };
        for md in &pf.mod_decls {
            let child_test = is_test_mod || md.in_cfg_test;
            let child_cfg = is_cfg_mod || md.is_cfg_gated;
            let parent_mk = extend_mod(&mk, &md.parent_mod);
            idx.known_mods.insert(parent_mk.clone());
            if let Some(target) = resolve_mod_file(&file, mk.mod_path.is_empty(), &md.parent_mod, &md.name, md.path_attr.as_deref(), parsed) {
                let mut child_path = parent_mk.mod_path;
                child_path.push(md.name.clone());
                let child_mk = ModKey { crate_dir: mk.crate_dir.clone(), target: mk.target.clone(), mod_path: child_path };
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

/// `is_root`: a crate root's `mod x;` files sit beside it, a child module's under its own directory.
fn resolve_mod_file(
    parent_file: &Path,
    is_root: bool,
    inline: &[String],
    name: &str,
    path_attr: Option<&str>,
    parsed: &BTreeMap<PathBuf, ParsedRustFile>,
) -> Option<PathBuf> {
    let dir = parent_file.parent()?;
    let stem = parent_file.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let mut base = if is_root || stem == "mod" {
        dir.to_path_buf()
    } else {
        dir.join(stem)
    };
    base.extend(inline);
    if let Some(attr) = path_attr {
        let from = if inline.is_empty() { dir } else { &base };
        let candidate = normalize_path(&from.join(attr));
        return parsed.contains_key(&candidate).then_some(candidate);
    }
    [base.join(format!("{name}.rs")), base.join(name).join("mod.rs")]
        .into_iter()
        .map(|p| normalize_path(&p))
        .find(|p| parsed.contains_key(p))
}

fn index_module_bindings(idx: &mut ModIndex, base_mod: &ModKey, pf: &ParsedRustFile, file_cfg: bool) {
    for (path, vis) in &pf.module_vis {
        let child = extend_mod(base_mod, path);
        idx.known_mods.insert(child.clone());
        idx.module_vis.entry(child).or_default().push(vis.clone());
    }
    for binding in &pf.item_bindings {
        if binding.in_cfg_test || !binding.scope.is_empty() || !binding.ns.contains(RustNs::TYPE) { continue; }
        let module = extend_mod(base_mod, &binding.mod_path);
        if binding.is_cfg_gated || file_cfg {
            idx.conditional_modules.insert(extend_mod(&module, std::slice::from_ref(&binding.name)));
        } else {
            idx.unconditional_types.insert(DeclKey { module, name: binding.name.clone() });
        }
    }
}

fn index_declarations(idx: &mut ModIndex, parsed: &BTreeMap<PathBuf, ParsedRustFile>) {
    for (file, pf) in parsed {
        for (base_mod, file_test, file_cfg) in idx.file_mod.get(file).cloned().unwrap_or_default() {
            if file_test { continue; }
            index_module_bindings(idx, &base_mod, pf, file_cfg);
            for decl in &pf.decls {
                let m = extend_mod(&base_mod, &decl.mod_path);
                idx.known_mods.insert(m.clone());
                let dk = DeclKey { module: m.clone(), name: decl.name.clone() };
                let mut d = decl.clone();
                if file_cfg { d.is_cfg_gated = true; }
                idx.decls.insert(dk.clone(), (file.clone(), d));
                idx.decls_by_mod.entry(m).or_default().push(dk);
            }
            for u in &pf.uses {
                idx.known_mods.insert(extend_mod(&base_mod, &u.mod_path));
            }
        }
    }
}
