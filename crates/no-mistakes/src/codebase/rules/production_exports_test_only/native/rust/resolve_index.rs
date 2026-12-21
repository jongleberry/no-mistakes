use super::parse::{ParsedRustFile, RustDecl, RustUse};
use super::resolve_paths::{extend_mod, is_local_or_ws_path, resolve_mod_path};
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
    pub(super) file_mod: HashMap<PathBuf, (ModKey, bool)>,
    pub(super) known_mods: HashSet<ModKey>,
    pub(super) decls: BTreeMap<DeclKey, (PathBuf, RustDecl)>,
    pub(super) reexports: HashMap<DeclKey, (ModKey, String)>,
    pub(super) glob_reexports: HashMap<ModKey, Vec<ModKey>>,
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
        known_mods: HashSet::new(),
        decls: BTreeMap::new(),
        reexports: HashMap::new(),
        glob_reexports: HashMap::new(),
        unanalyzable: Vec::new(),
        broken_crates: initial_broken.clone(),
    };
    let mut attached: HashSet<PathBuf> = HashSet::new();
    let mut queue: VecDeque<(PathBuf, ModKey, bool)> = VecDeque::new();
    for (dir, pkg) in &ws.packages {
        let targets = parsed
            .keys()
            .filter(|p| ws.owner_dir(p) == Some(dir.as_path()) && ws.target_roots.contains(*p));
        for root in pkg.library.iter().chain(targets) {
            if parsed.contains_key(root) && attached.insert(root.clone()) {
                let target = if pkg.library.as_ref() == Some(root) {
                    String::new()
                } else {
                    root.display().to_string()
                };
                let key = ModKey { crate_dir: dir.clone(), target, mod_path: Vec::new() };
                queue.push_back((root.clone(), key, false));
            }
        }
    }
    while let Some((file, mk, is_test_mod)) = queue.pop_front() {
        idx.known_mods.insert(mk.clone());
        idx.file_mod.insert(file.clone(), (mk.clone(), is_test_mod));
        let Some(pf) = parsed.get(&file) else { continue };
        for md in &pf.mod_decls {
            let child_test = is_test_mod || md.in_cfg_test;
            let parent_mk = extend_mod(&mk, &md.parent_mod);
            idx.known_mods.insert(parent_mk.clone());
            if let Some(target) = resolve_mod_file(&file, mk.mod_path.is_empty(), &md.parent_mod, &md.name, md.path_attr.as_deref(), parsed) {
                let mut child_path = parent_mk.mod_path.clone();
                child_path.push(md.name.clone());
                let child_mk = ModKey { crate_dir: mk.crate_dir.clone(), target: mk.target.clone(), mod_path: child_path };
                if attached.insert(target.clone()) {
                    queue.push_back((target, child_mk, child_test));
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
                idx.file_mod.insert(file.clone(), (mk, false));
            }
        }
    }
    for (file, pf) in parsed {
        let Some((base_mod, file_test)) = idx.file_mod.get(file).cloned() else { continue };
        if file_test { continue; }
        for decl in &pf.decls {
            let m = extend_mod(&base_mod, &decl.mod_path);
            idx.known_mods.insert(m.clone());
            idx.decls.insert(DeclKey { module: m, name: decl.name.clone() }, (file.clone(), decl.clone()));
        }
    }
    index_reexports(ctx, ws, parsed, &mut idx);
    idx
}

fn index_reexports(
    ctx: &NativeContext<'_>,
    ws: &OrdinaryWorkspace,
    parsed: &BTreeMap<PathBuf, ParsedRustFile>,
    idx: &mut ModIndex,
) {
    for (file, pf) in parsed {
        let Some((base_mod, file_test)) = idx.file_mod.get(file).cloned() else { continue };
        if file_test { continue; }
        for u in pf.uses.iter().filter(|u| u.is_reexport) {
            let cur_mod = extend_mod(&base_mod, &u.mod_path);
            if u.is_glob {
                match resolve_mod_path(&cur_mod, &u.segments, ws, idx) {
                    Some(target_mod) => idx.glob_reexports.entry(cur_mod).or_default().push(target_mod),
                    None => unresolved_reexport(ctx, ws, idx, file, u, &cur_mod, &u.segments),
                }
            } else if u.segments.len() >= 2 {
                let (mod_segs, item) = (&u.segments[..u.segments.len() - 1], &u.segments[u.segments.len() - 1]);
                match resolve_mod_path(&cur_mod, mod_segs, ws, idx) {
                    Some(target_mod) => {
                        let exported = u.alias.clone().unwrap_or_else(|| item.clone());
                        idx.reexports.insert(DeclKey { module: cur_mod, name: exported }, (target_mod, item.clone()));
                    }
                    None => unresolved_reexport(ctx, ws, idx, file, u, &cur_mod, mod_segs),
                }
            }
        }
    }
}

/// A local `pub use` that does not resolve (for example into a macro-generated module) hides
/// exports from the index, so the crate cannot be judged.
fn unresolved_reexport(
    ctx: &NativeContext<'_>,
    ws: &OrdinaryWorkspace,
    idx: &mut ModIndex,
    file: &Path,
    u: &RustUse,
    cur_mod: &ModKey,
    segments: &[String],
) {
    let mut child = cur_mod.clone();
    child.mod_path.extend(segments.first().cloned());
    let local = is_local_or_ws_path(cur_mod, segments, ws) || idx.known_mods.contains(&child);
    if ctx.options.test(file) || !local {
        return;
    }
    let path = u.segments.join("::");
    let path = if u.is_glob { format!("{path}::*") } else { path };
    idx.unanalyzable.push((
        file.to_path_buf(),
        u.line,
        format!("unresolved Rust re-export `pub use {path}`"),
    ));
    idx.broken_crates.insert(cur_mod.crate_dir.clone());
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
