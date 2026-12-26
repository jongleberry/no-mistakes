use super::{
    modules::{declared_files, ParsedFile},
    syntax, Package,
};
use crate::codebase::lang_frontends::source_text::{read_or_record, SourceLanguage};
use crate::codebase::ts_source::SourceStore;
use crate::fx::{FxHashMap, FxHashSet, PathSet};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(super) mod build;
mod dispatch;
mod records;
mod shadows;
pub(super) use records::{find_owner, record_owner, TargetOwners};

pub(super) struct OwnershipInput<'a, 'b> {
    pub(super) files: &'a [PathBuf],
    pub(super) inventory: &'a PathSet,
    pub(super) roots: &'b PathSet,
    pub(super) external: &'b [(PathBuf, PathBuf)],
    pub(super) graph: &'b super::WorkspaceDepGraph,
    pub(super) raw: &'b FxHashMap<PathBuf, toml::Value>,
    pub(super) packages: &'a FxHashMap<PathBuf, Package>,
}

pub(super) fn owned_files<'a>(
    input: OwnershipInput<'a, '_>,
    owners: &mut TargetOwners,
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
        graph,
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
    let ordinary = targets.iter().map(|(target, owner)| (target, owner, false));
    let scripts = graph.packages.iter().filter_map(|(dir, meta)| {
        Some((meta.build_script.as_ref().filter(|_| plan_mode)?, dir, true))
    });
    // A shared module can inherit a macro from any target that reaches it.
    // Private definitions in disjoint targets cannot shadow its calls.
    let mut shadowed = FxHashMap::default();
    for (target, owner, is_build) in ordinary.chain(scripts) {
        let Some(target) = inventory.get(target) else {
            continue;
        };
        let mut build = build::BuildFiles::default();
        let mut visited = FxHashSet::default();
        let mut macros = shadows::Target::default();
        let mut pending = vec![(target.as_path(), true)];
        while let Some((file, directory_owned)) = pending.pop() {
            if !visited.insert((file, directory_owned)) {
                continue;
            }
            record_owner(owners, file.to_path_buf(), owner);
            let Some(source) = parsed.entry(file).or_insert_with(|| parse(file, sources)) else {
                continue;
            };
            macros.record(file, source);
            if is_build {
                build.modules(file, source, inventory, directory_owned, &mut pending);
            } else {
                for declaration in &source.modules {
                    let children =
                        declared_files(file, declaration, inventory, directory_owned, plan_mode);
                    for child in children {
                        pending.push((child.file, roots.contains(child.file) || child.by_path));
                    }
                }
            }
            if !plan_mode {
                continue;
            }
            let effective_dir_owned = directory_owned
                || (!is_build && roots.contains(file))
                || file.file_name().is_some_and(|name| name == "mod.rs");
            let inc_mod_dir = if effective_dir_owned {
                file.parent().unwrap_or(file).to_path_buf()
            } else {
                file.parent()
                    .unwrap_or(file)
                    .join(file.file_stem().unwrap_or_default())
            };
            for inc in source
                .includes
                .iter()
                .filter(|inc| !is_build || !inc.test_only)
            {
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
                    macros.attach(file, child);
                    pending.push((child, child.parent() == Some(inc_mod_dir.as_path())));
                } else if is_build {
                    build.incomplete = true;
                }
            }
        }
        if is_build {
            build
                .files
                .extend(visited.into_iter().map(|(path, _)| path.to_owned()));
            owners.builds.insert(owner.clone(), build);
        }
        macros.finish(target, packages.get(owner), raw.get(owner), &mut shadowed);
    }
    if plan_mode {
        dispatch::check(&parsed, owners, packages, graph, &mut shadowed);
    }
    for (file, line) in shadowed {
        if let Some(Some(source)) = parsed.get_mut(file) {
            source.unjudgeable_test_macro = true;
            source.unresolved_fixture_read = true;
            let kind = syntax::macros::conditions::Kind::UnjudgeableMacro;
            source.why.note(kind, Some(line));
        }
    }
    files
        .iter()
        .filter_map(|file| {
            let mut parsed = parsed.remove(file.as_path())?;
            let Some(owner_dir) = find_owner(file, owners, packages) else {
                if plan_mode {
                    owners.record_shared(file, parsed.as_ref(), sources);
                }
                return None;
            };
            let (dir, package) = packages.get_key_value(owner_dir)?;
            let owner = dir.as_path();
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
                    let kind = syntax::macros::conditions::Kind::UnjudgeableMacro;
                    source.why.note(kind, None);
                }
            }
            if plan_mode {
                owners.record(file, parsed.as_ref(), sources);
            }
            Some((file, owner, parsed))
        })
        .collect()
}

fn parse(file: &Path, sources: &SourceStore) -> Option<syntax::Parsed> {
    if let Some(parsed) = sources.take_rust_projection(file) {
        return parsed.map(|projection| projection.0);
    }
    let source = read_or_record(file, SourceLanguage::Rust, sources)?;
    sources.record_rust_parse();
    let syntax = syn::parse_file(&source);
    if let Err(error) = &syntax {
        sources.record_rust_parse_error_line(file, error.span().start().line);
    }
    if let Some(plan) = sources.rust_scans.get() {
        plan.project(file, syntax.as_ref());
    }
    syntax.ok().as_ref().map(syntax::project)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
