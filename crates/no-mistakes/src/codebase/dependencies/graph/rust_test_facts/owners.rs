use super::{
    modules::{declared_file, ParsedFile},
    syntax, Package,
};
use crate::codebase::ts_source::SourceStore;
use crate::fx::{FxHashMap, FxHashSet, PathSet};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(super) fn find_owner<'a>(
    path: &'a Path,
    target_owners: &'a FxHashMap<PathBuf, Option<PathBuf>>,
    crates: &FxHashMap<PathBuf, Package>,
) -> Option<&'a Path> {
    if let Some(owner) = target_owners.get(path) {
        return owner.as_deref();
    }
    path.ancestors()
        .find(|ancestor| crates.contains_key(*ancestor))
}

pub(super) fn record_owner(
    owners: &mut FxHashMap<PathBuf, Option<PathBuf>>,
    file: PathBuf,
    owner: &Path,
) {
    owners
        .entry(file)
        .and_modify(|existing| {
            if existing.as_deref() != Some(owner) {
                *existing = None;
            }
        })
        .or_insert_with(|| Some(owner.to_path_buf()));
}

pub(super) struct OwnershipInput<'a, 'b> {
    pub(super) files: &'a [PathBuf],
    pub(super) inventory: &'a PathSet,
    pub(super) roots: &'b PathSet,
    pub(super) external: &'b [(PathBuf, PathBuf)],
    pub(super) raw: &'b FxHashMap<PathBuf, toml::Value>,
    pub(super) packages: &'a FxHashMap<PathBuf, Package>,
}

pub(super) fn owned_files<'a>(
    input: OwnershipInput<'a, '_>,
    owners: &mut FxHashMap<PathBuf, Option<PathBuf>>,
    sources: &SourceStore,
    plan_mode: bool,
) -> Vec<ParsedFile<'a>> {
    let OwnershipInput {
        files,
        inventory,
        roots,
        external,
        packages,
        raw,
    } = input;
    let mut parsed: FxHashMap<&'a Path, Option<syntax::Parsed>> = files
        .par_iter()
        .filter(|file| file.extension().is_some_and(|ext| ext == "rs"))
        .filter(|file| find_owner(file, owners, packages).is_some())
        .map(|file| (file.as_path(), parse(file, sources)))
        .collect();
    let mut targets = external.to_vec();
    targets.extend(parsed.keys().filter_map(|&file| {
        let owner = find_owner(file, owners, packages)?;
        let package = packages.get(owner)?;
        let entrypoint = roots.contains(file) || package.inferred_directory(file, owner).is_some();
        (entrypoint && file.starts_with(owner)).then(|| (file.to_path_buf(), owner.to_path_buf()))
    }));
    // A shared module can inherit a macro from any target that reaches it.
    // Private definitions in disjoint targets cannot shadow its calls.
    let mut shadowed = FxHashSet::default();
    for (target, owner) in &targets {
        let Some(target) = inventory.get(target) else {
            continue;
        };
        let mut visited = FxHashSet::default();
        let mut defines_format = false;
        let mut calls = Vec::new();
        let mut pending = vec![(target.as_path(), true)];
        while let Some((file, directory_owned)) = pending.pop() {
            if !visited.insert((file, directory_owned)) {
                continue;
            }
            record_owner(owners, file.to_path_buf(), owner);
            let Some(source) = parsed.entry(file).or_insert_with(|| parse(file, sources)) else {
                continue;
            };
            defines_format |= source.macro_defs.iter().any(|name| name == "format");
            if source.macro_names.contains("format") {
                calls.push(file);
            }
            for declaration in &source.modules {
                if let Some(child) = declared_file(file, declaration, inventory, directory_owned) {
                    pending.push((child, roots.contains(child) || declaration.path.is_some()));
                }
            }
            if !plan_mode {
                continue;
            }
            let effective_dir_owned = directory_owned
                || roots.contains(file)
                || file.file_name().is_some_and(|name| name == "mod.rs");
            let inc_mod_dir = if effective_dir_owned {
                file.parent().unwrap_or(file).to_path_buf()
            } else {
                file.parent()
                    .unwrap_or(file)
                    .join(file.file_stem().unwrap_or_default())
            };
            for inc in &source.includes {
                let base = if inc.manifest_relative {
                    owner.to_path_buf()
                } else {
                    file.parent().unwrap_or(file).to_path_buf()
                };
                if let Some(child) = inventory
                    .get(&crate::codebase::ts_resolver::normalize_path(
                        &base.join(&inc.path),
                    ))
                    .map(PathBuf::as_path)
                {
                    pending.push((child, child.parent() == Some(inc_mod_dir.as_path())));
                }
            }
        }
        if defines_format {
            shadowed.extend(calls);
        }
    }
    files
        .iter()
        .filter_map(|file| {
            let mut parsed = parsed.remove(file.as_path())?;
            let owner_dir = find_owner(file, owners, packages)?;
            let (dir, package) = packages.get_key_value(owner_dir)?;
            let owner = dir.as_path();
            if let Some(source) = parsed.as_mut() {
                source.unjudgeable_test_macro |= shadowed.contains(file.as_path());
            }
            if let Some(source) = parsed.as_mut().filter(|p| p.std_feature_cfg) {
                // Only modern editions resolve absolute paths via the extern prelude.
                if package.legacy(|| Some(file))
                    || source
                        .bindings
                        .iter()
                        .any(|binding| binding.name == "std" && binding.path.import.is_none())
                    || raw
                        .get(owner)
                        .is_none_or(super::manifests::workspace_deps::binds_std)
                {
                    source.unjudgeable_test_macro = true;
                    source.unresolved_fixture_read = true;
                }
            }
            Some((file, owner, parsed))
        })
        .collect()
}

fn parse(file: &Path, sources: &SourceStore) -> Option<syntax::Parsed> {
    if let Some(parsed) = sources.take_rust_projection(file) {
        return parsed.map(|projection| projection.0);
    }
    let source = sources.read_path(file).ok()?;
    sources.record_rust_parse();
    let syntax = syn::parse_file(&source);
    if let Some(plan) = sources.rust_scans.get() {
        plan.project(file, syntax.as_ref());
    }
    syntax.ok().as_ref().map(syntax::project)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
