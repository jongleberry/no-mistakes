//! Resolves absolute Python imports that a repository-relative module name misses.
//!
//! `shop.pricing` can live in `src/shop/pricing.py`, in a service folder, or in
//! another configured package. Python searches import roots, so this derives the
//! roots of each configured package and looks the written name up in them.

use super::super::facts::LangFactMap;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{FxHashMap, FxHashSet};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[path = "python_root_gaps.rs"]
mod gaps;
use gaps::{ambiguous, missing_root, module_files, unconfigured, Holders};

struct Package {
    name: String,
    dir: PathBuf,
    /// Import roots. The flag marks a root whose own `.py` files are top-level
    /// modules. Elsewhere `import redis` beside a `redis.py` means the library.
    roots: Vec<(PathBuf, bool)>,
}

pub(super) fn resolve(
    root: &Path,
    all_files: &[PathBuf],
    roots: &[PathBuf],
    names: &[String],
    absolute: &FxHashSet<String>,
    facts: &mut LangFactMap,
    sources: &SourceStore,
) -> super::names::Modules {
    let regular: FxHashSet<&Path> = all_files
        .iter()
        .filter(|path| path.ends_with("__init__.py"))
        .filter_map(|path| path.parent())
        .collect();
    let packages = packages(root, roots, names, &regular, absolute, facts);
    let files = module_files(all_files, roots, facts);
    let first_segments: FxHashSet<&str> = files
        .iter()
        .filter_map(|path| path.strip_prefix(root).ok())
        .flat_map(|rel| rel.iter().chain(rel.file_stem()))
        .filter_map(|part| part.to_str())
        .collect();
    let holders = Holders::new(root, &regular, &files);
    let mut gaps = BTreeMap::new();
    let mut resolved = super::names::Modules::new();
    for file in facts.files.values() {
        let Some(own) = packages
            .iter()
            .position(|package| Some(&package.name) == file.package.as_ref())
        else {
            continue;
        };
        let mut targets = BTreeMap::new();
        for import in file
            .imports
            .iter()
            .filter(|import| first_segments.contains(import.split('.').next().unwrap_or_default()))
        {
            let mut found = packages[own].find(facts, import, true);
            if found.is_empty() {
                // The importer's own folder comes before another package.
                let missing = missing_root(facts, &regular, &packages[own], &file.path, import);
                if let Some(dir) = missing {
                    gaps.entry(unconfigured(root, import, dir))
                        .or_insert_with(|| file.path.clone());
                    continue;
                }
                // Python stops at the first `app` package, so a name missing
                // from the importer's own one is not in another service's.
                let top = import.split('.').next().unwrap_or_default();
                if !packages[own].find(facts, top, true).is_empty() {
                    continue;
                }
                found = packages
                    .iter()
                    .flat_map(|package| package.find(facts, import, false))
                    .collect();
                if found.is_empty() {
                    for message in holders.missing(facts, &packages[own], &file.path, import) {
                        gaps.entry(message).or_insert_with(|| file.path.clone());
                    }
                }
            }
            if found.len() > 1 {
                gaps.entry(ambiguous(root, import, &found))
                    .or_insert_with(|| file.path.clone());
            } else if let Some(target) = found.first() {
                targets.insert(import.clone(), (*target).clone());
            }
        }
        resolved.insert(file.path.clone(), targets);
    }
    for (path, targets) in &resolved {
        if let Some(file) = facts.files.get_mut(path) {
            file.resolved_imports = targets.values().filter(|p| *p != path).cloned().collect();
        }
    }
    if !gaps.is_empty() {
        let gaps = gaps.into_iter().map(|(message, file)| (file, message));
        sources.record_python_import_gaps(root, gaps.collect());
    }
    resolved
}

fn packages(
    root: &Path,
    dirs: &[PathBuf],
    names: &[String],
    regular: &FxHashSet<&Path>,
    absolute: &FxHashSet<String>,
    facts: &LangFactMap,
) -> Vec<Package> {
    let mut packages: Vec<Package> = dirs
        .iter()
        .zip(names)
        .map(|(dir, name)| {
            let mut roots = vec![(root.to_path_buf(), false)];
            let mut top = dir.as_path();
            if !regular.contains(dir.as_path()) {
                roots.push((dir.clone(), true));
                let src = dir.join("src");
                if !regular.contains(src.as_path()) {
                    roots.push((src, true));
                }
            }
            while let Some(parent) = top.parent().filter(|parent| regular.contains(parent)) {
                top = parent;
            }
            if let Some(parent) = top.parent().filter(|_| dir != root) {
                roots.push((parent.to_path_buf(), false));
            }
            Package {
                name: name.trim_end_matches('/').to_string(),
                dir: dir.clone(),
                roots,
            }
        })
        .collect();
    // A folder imported by its own name is a package, not an import root for
    // its files, even without an `__init__.py`. A relative import says nothing.
    let mut by_folder: FxHashMap<&str, Vec<usize>> = FxHashMap::default();
    for (index, dir) in dirs.iter().enumerate() {
        if let Some(folder) = dir.file_name().and_then(|name| name.to_str()) {
            by_folder.entry(folder).or_default().push(index);
        }
    }
    for import in absolute {
        let Some((folder, _)) = import.split_once('.') else {
            continue;
        };
        for &index in by_folder.get(folder).into_iter().flatten() {
            let dir = &dirs[index];
            let target = dir
                .parent()
                .and_then(|parent| locate(facts, parent, import));
            if target.is_some_and(|path| path.starts_with(dir)) {
                for (_, modules) in packages[index].roots.iter_mut().filter(|(r, _)| r == dir) {
                    *modules = false;
                }
            }
        }
    }
    packages
}

impl Package {
    /// The package's files that `import` can name. Another package's top-level
    /// modules are left out: `import redis` there means the library.
    fn find<'a>(&self, facts: &'a LangFactMap, import: &str, own: bool) -> BTreeSet<&'a PathBuf> {
        self.roots
            .iter()
            .filter_map(|(dir, modules)| {
                locate(facts, dir, import)
                    .filter(|path| own && *modules || !is_module(import, path))
            })
            .filter(|path| facts.files[*path].package.as_ref() == Some(&self.name))
            .collect()
    }
}

fn is_module(import: &str, path: &Path) -> bool {
    !import.contains('.') && !path.ends_with("__init__.py")
}

fn locate<'a>(facts: &'a LangFactMap, dir: &Path, import: &str) -> Option<&'a PathBuf> {
    let base = import.split('.').fold(dir.to_path_buf(), |mut path, part| {
        path.push(part);
        path
    });
    [base.join("__init__.py"), base.with_extension("py")]
        .iter()
        .find_map(|path| facts.files.get_key_value(path))
        .map(|(path, _)| path)
}
