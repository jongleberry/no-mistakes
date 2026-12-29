//! Resolves absolute Python imports that a repository-relative module name misses.
//!
//! `shop.pricing` can live in `src/shop/pricing.py`, in a service folder, or in
//! another configured package. Search the import roots of each package.

use super::super::facts::LangFactMap;
use crate::fx::{FxHashMap, FxHashSet};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[path = "python_root_gaps.rs"]
mod gaps;
#[path = "python_initializers.rs"]
mod initializers;
use gaps::{ambiguous, missing_root, module_files, note, unconfigured, Holders};

type Diagnostics = BTreeMap<String, (PathBuf, bool)>;

pub(super) struct Package {
    pub(super) name: String,
    pub(super) dir: PathBuf,
    /// Import roots. The flag marks a root whose own `.py` files are top-level
    /// modules. Elsewhere `import redis` beside a `redis.py` means the library.
    roots: Vec<(PathBuf, bool)>,
}

pub(super) struct Resolution<'a> {
    pub(super) modules: super::names::Modules,
    pub(super) gaps: Vec<(PathBuf, String)>,
    pub(super) packages: Vec<Package>,
    pub(super) active: super::names::Receivers<'a>,
}

pub(super) fn resolve<'a>(
    root: &Path,
    all_files: &[PathBuf],
    (roots, names): (&[PathBuf], &[String]),
    absolute: &FxHashSet<String>,
    (bindings, fixtures): super::names::PythonScopes<'a, '_>,
    facts: &mut LangFactMap,
    inventory: &[PathBuf],
) -> Resolution<'a> {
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
    let in_repository =
        |name: &str| first_segments.contains(name.split('.').next().unwrap_or_default());
    let folders = namespace_folders(root, facts.files.values());
    let holders = Holders::new(root, &regular, &files);
    let mut gaps = BTreeMap::new();
    let mut resolved = super::names::Modules::new();
    let mut strings = Vec::new();
    let mut unresolved = BTreeMap::<PathBuf, Vec<String>>::new();
    for file in facts.files.values() {
        let Some(own) = packages
            .iter()
            .position(|package| Some(&package.name) == file.package.as_ref())
        else {
            continue;
        };
        let mut targets = BTreeMap::new();
        let resolve = |import: &str, gaps: &mut Diagnostics| -> Result<Option<PathBuf>, ()> {
            if !in_repository(import) {
                return Ok(None);
            }
            let mut found = packages[own].find(facts, import, true);
            if found.is_empty() {
                // The importer's own folder comes before another package.
                let missing = missing_root(facts, &regular, &packages[own], &file.path, import);
                if let Some(dir) = missing {
                    note(gaps, unconfigured(root, import, dir), &file.path, true);
                    return Ok(None);
                }
                // Python stops at the first `app` package, so a name missing
                // from the importer's own one is not in another service's.
                let top = import.split('.').next().unwrap_or_default();
                if !packages[own].find(facts, top, true).is_empty() {
                    return Ok(None);
                }
                found = packages
                    .iter()
                    .flat_map(|package| package.find(facts, import, false))
                    .collect();
                if found.is_empty() {
                    for (message, proven) in
                        holders.missing(facts, &packages[own], &file.path, import)
                    {
                        note(gaps, message, &file.path, proven || import.contains('.'));
                    }
                }
            }
            if found.len() > 1 {
                note(gaps, ambiguous(root, import, &found), &file.path, true);
                return Err(());
            }
            Ok(found.first().map(|target| (*target).clone()))
        };
        for import in &file.imports {
            if let Ok(Some(path)) = resolve(import, &mut gaps) {
                targets.insert(import.clone(), path);
            }
        }
        if let Some(scope) = bindings.get(&file.path) {
            for target in &scope.targets {
                if !in_repository(&target.value) {
                    strings.push((file.path.clone(), own, target, Ok(None), BTreeMap::new()));
                    continue;
                }
                let mut prefix = target.value.as_str();
                let mut diagnostics = BTreeMap::new();
                let result = loop {
                    let Ok(found) = resolve(prefix, &mut diagnostics) else {
                        break Err(());
                    };
                    if let Some(path) = found {
                        break Ok(Some((prefix.to_owned(), path)));
                    }
                    let Some((parent, _)) = prefix.rsplit_once('.') else {
                        break Ok(None);
                    };
                    prefix = parent;
                };
                strings.push((file.path.clone(), own, target, result, diagnostics));
            }
        }
        resolved.insert(file.path.clone(), targets);
    }
    // Ordinary import-root advice is shared. A missing patch needs a
    // location in every file that refers to the target.
    let mut missing_patches = BTreeSet::new();
    let active = super::names::receivers(facts, &resolved, bindings, fixtures);
    let mut calls = super::names::Modules::new();
    // Star providers can be in a later file. Validate the call only after
    // ordinary imports have resolved, without making its string a binding.
    for (source, own, target, result, mut diagnostics) in strings {
        if !target.visible(&resolved, bindings, &source, facts, &active) {
            continue;
        }
        // A directory link can supply a module absent from the inventory.
        if matches!(result, Ok(None)) {
            unresolved
                .entry(source.clone())
                .or_default()
                .push(target.value.clone());
        }
        if !in_repository(&target.value) {
            continue;
        }
        if result
            .as_ref()
            .is_ok_and(|path| target.missing_patch_module(path.as_ref(), bindings))
        {
            // The repository-wide prefilter only identifies candidates.
            // A missing patch needs a top-level name on this importer's path.
            let top = target.value.split('.').next().unwrap_or_default();
            let package = &packages[own];
            let local = !package.find(facts, top, true).is_empty()
                || package.roots.iter().any(|(dir, _)| {
                    folders.contains(&(package.name.as_str(), dir.join(top).as_path()))
                });
            if !local {
                // Unconfigured directories can also contain unrelated names.
                diagnostics.retain(|_, (_, candidate)| *candidate);
            } else if diagnostics.is_empty() {
                missing_patches.insert((source.clone(), format!("Cannot resolve patch target module {}. Check the dotted name or run the package tests.", target.value)));
            }
        }
        for (message, (file, candidate)) in diagnostics {
            note(&mut gaps, message, &file, candidate);
        }
        if let Ok(Some((name, path))) = result {
            calls.entry(source).or_default().insert(name, path);
        }
    }
    facts.unresolved_modules = unresolved;
    initializers::link(facts, &resolved, &calls, &packages, inventory);
    let gaps = gaps
        .into_iter()
        .map(|(message, (file, _))| (file, message))
        .chain(missing_patches)
        .collect();
    Resolution {
        modules: resolved,
        gaps,
        packages,
        active,
    }
}

include!("python_packages.rs");
