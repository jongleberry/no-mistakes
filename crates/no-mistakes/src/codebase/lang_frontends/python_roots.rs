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
use gaps::{ambiguous, missing_root, module_files, unconfigured, Holders};

pub(super) struct Package {
    pub(super) name: String,
    dir: PathBuf,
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
    bindings: &'a BTreeMap<PathBuf, super::Names>,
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
    let holders = Holders::new(root, &regular, &files);
    let mut gaps = BTreeMap::new();
    let mut resolved = super::names::Modules::new();
    let mut strings = Vec::new();
    for file in facts.files.values() {
        let Some(own) = packages
            .iter()
            .position(|package| Some(&package.name) == file.package.as_ref())
        else {
            continue;
        };
        let mut targets = BTreeMap::new();
        let resolve =
            |import: &str, gaps: &mut BTreeMap<String, PathBuf>| -> Result<Option<PathBuf>, ()> {
                if !in_repository(import) {
                    return Ok(None);
                }
                let mut found = packages[own].find(facts, import, true);
                if found.is_empty() {
                    // The importer's own folder comes before another package.
                    let missing = missing_root(facts, &regular, &packages[own], &file.path, import);
                    if let Some(dir) = missing {
                        gaps.entry(unconfigured(root, import, dir))
                            .or_insert_with(|| file.path.clone());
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
                        for message in holders.missing(facts, &packages[own], &file.path, import) {
                            gaps.entry(message).or_insert_with(|| file.path.clone());
                        }
                    }
                }
                if found.len() > 1 {
                    gaps.entry(ambiguous(root, import, &found))
                        .or_insert_with(|| file.path.clone());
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
                // Like ordinary imports, external patch targets have no local edge or gap.
                if !in_repository(&target.value) {
                    continue;
                }
                let mut prefix = target.value.as_str();
                let mut diagnostics = BTreeMap::new();
                let mut resolved_path = None;
                while let Ok(found) = resolve(prefix, &mut diagnostics) {
                    if let Some(path) = found {
                        resolved_path = Some((prefix.to_owned(), path));
                        break;
                    }
                    let Some((parent, _)) = prefix.rsplit_once('.') else {
                        break;
                    };
                    prefix = parent;
                }
                strings.push((file.path.clone(), target, resolved_path, diagnostics));
            }
        }
        resolved.insert(file.path.clone(), targets);
    }
    let active = super::names::receivers(facts, &resolved, bindings);
    let mut calls = super::names::Modules::new();
    // Star providers can be in a later file. Validate the call only after
    // ordinary imports have resolved, without making its string a binding.
    for (source, target, path, diagnostics) in strings {
        if !target.visible(&resolved, bindings, &source, facts, &active) {
            continue;
        }
        if diagnostics.is_empty() && target.missing_patch_module(path.as_ref(), bindings) {
            gaps.entry(format!("Cannot resolve patch target module {}. Check the dotted name or run the package tests.", target.value))
                .or_insert_with(|| source.clone());
        }
        for (message, file) in diagnostics {
            gaps.entry(message).or_insert(file);
        }
        if let Some((name, path)) = path {
            calls.entry(source).or_default().insert(name, path);
        }
    }
    initializers::link(facts, &resolved, &calls, &packages, inventory);
    let gaps = gaps
        .into_iter()
        .map(|(message, file)| (file, message))
        .collect();
    Resolution {
        modules: resolved,
        gaps,
        packages,
        active,
    }
}

include!("python_packages.rs");
