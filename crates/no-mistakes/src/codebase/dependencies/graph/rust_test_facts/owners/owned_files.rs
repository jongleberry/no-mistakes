use super::super::manifest_files::fixture_directory;
use super::super::manifests::workspace_deps;
use super::super::RustUncertaintyKind;
use super::{declared_file, find_owner, parse, record_owner, syntax, OwnershipInput, ParsedFile};
use crate::codebase::ts_source::SourceStore;
use crate::fx::{FxHashMap, FxHashSet};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(in super::super) fn owned_files<'a>(
    input: OwnershipInput<'a, '_>,
    owners: &mut FxHashMap<PathBuf, Option<PathBuf>>,
    sources: &SourceStore,
    plan_mode: bool,
) -> (Vec<ParsedFile<'a>>, super::UnownedScans) {
    let OwnershipInput {
        root,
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
        .filter(|file| {
            find_owner(file, owners, packages).is_some()
                || (plan_mode && file.starts_with(root) && fixture_directory(root, file).is_none())
        })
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
            if source.macro_names.iter().any(|(name, _)| name == "format") {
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
    let mut unowned = FxHashMap::default();
    let owned = files
        .iter()
        .filter_map(|file| {
            let mut parsed = parsed.remove(file.as_path())?;
            let Some(owner_dir) = find_owner(file, owners, packages) else {
                if plan_mode && file.starts_with(root) && fixture_directory(root, file).is_none() {
                    unowned.insert((*file).clone(), parsed);
                }
                return None;
            };
            let (dir, package) = packages.get_key_value(owner_dir)?;
            let owner = dir.as_path();
            if let Some(source) = parsed.as_mut() {
                if shadowed.contains(file.as_path()) {
                    source.unjudgeable_test_macro = true;
                    if let Some(line) = source.macro_line("format") {
                        source.uncertain(RustUncertaintyKind::UnjudgeableTestMacro, line);
                    }
                }
            }
            if let Some(source) = parsed.as_mut().filter(|p| p.std_feature_cfg) {
                // Only modern editions resolve absolute paths via the extern prelude.
                if package.legacy(|| Some(file))
                    || source
                        .bindings
                        .iter()
                        .any(|binding| binding.name == "std" && binding.path.import.is_none())
                    || raw.get(owner).is_none_or(workspace_deps::binds_std)
                {
                    source.unjudgeable_test_macro = true;
                    source.unresolved_fixture_read = true;
                    if let Some(line) = source.std_feature_cfg_line {
                        source.uncertain(RustUncertaintyKind::UnresolvedFixtureRead, line);
                        source.uncertain(RustUncertaintyKind::UnjudgeableTestMacro, line);
                    }
                }
            }
            Some((file, owner, parsed))
        })
        .collect();
    (owned, super::UnownedScans { files: unowned })
}
