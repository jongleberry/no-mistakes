use super::{
    modules::{ModuleFiles, ParsedFile},
    syntax, Package,
};
use crate::codebase::lang_frontends::source_text::{read_or_record, SourceLanguage};
use crate::codebase::ts_source::SourceStore;
use crate::fx::{FxHashMap, FxHashSet, PathSet};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

impl super::RustTestFacts {
    pub fn owner<'a>(&'a self, path: &'a Path) -> Option<&'a Path> {
        find_owner(path, &self.target_owners, &self.crates)
    }
}

pub(super) mod build;
mod dispatch;
mod origins;
mod records;
mod shadows;
#[cfg(any(test, feature = "test-support"))]
pub use records::parse_rust_for_test;
pub(super) use records::{find_owner, record_owner, OwnershipInput, TargetOwners};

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
        links,
        failed_manifests_empty,
    } = input;
    let module_files = ModuleFiles { inventory, links };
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
    let mut shadowed = FxHashMap::default();
    let (mut bench_reached, mut non_bench_reached) = (PathSet::default(), PathSet::default());
    for (target, owner) in &targets {
        let Some(target) = inventory.get(target) else {
            continue;
        };
        let is_bench = dispatch::is_non_test_bench_target(
            target,
            owner,
            packages,
            graph,
            failed_manifests_empty,
        );
        let reached = if is_bench {
            &mut bench_reached
        } else {
            &mut non_bench_reached
        };
        let mut visited = FxHashSet::default();
        let mut origins = origins::Target::default();
        let mut macros = shadows::Target::default();
        let mut pending = vec![(target.as_path(), true)];
        while let Some((file, directory_owned)) = pending.pop() {
            if !visited.insert((file, directory_owned)) {
                continue;
            }
            reached.insert(file.to_path_buf());
            record_owner(owners, file.to_path_buf(), owner);
            let Some(source) = parsed.entry(file).or_insert_with(|| parse(file, sources)) else {
                origins.missing();
                continue;
            };
            origins.record(file, source);
            macros.record(file, source);
            for declaration in &source.modules {
                let children =
                    module_files.declared_files(file, declaration, directory_owned, plan_mode);
                for child in children {
                    pending.push((child.file, roots.contains(child.file) || child.by_path));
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
                for child in module_files
                    .get_all(&crate::codebase::ts_resolver::normalize_path(
                        &base.join(&inc.path),
                    ))
                    .into_iter()
                    .map(PathBuf::as_path)
                {
                    macros.attach(file, child);
                    pending.push((child, child.parent() == Some(inc_mod_dir.as_path())));
                }
            }
        }
        origins.finish(
            target,
            packages.get(owner),
            raw.get(owner),
            graph.dependency_overrides,
            &mut shadowed,
        );
        macros.finish(target, packages.get(owner), raw.get(owner), &mut shadowed);
    }
    if plan_mode {
        for (dir, meta) in &graph.packages {
            if let Some(script) = meta.build_script.as_ref().and_then(|s| inventory.get(s)) {
                let build =
                    build::BuildFiles::collect(dir, script, &module_files, &mut parsed, sources);
                owners.builds.insert(dir.clone(), build);
            }
        }
        let bench_only =
            dispatch::bench_only_set(failed_manifests_empty, bench_reached, &non_bench_reached);
        dispatch::check(&parsed, owners, packages, graph, &bench_only, &mut shadowed);
        owners.bench_only_shared = bench_only;
    }
    origins::unattached(&parsed, owners, &mut shadowed);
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
            records::check_std_feature_cfg(file, owner, package, raw, parsed.as_mut());
            if plan_mode {
                owners.record(file, parsed.as_ref(), sources);
            }
            Some((file, owner, parsed))
        })
        .collect()
}

pub(super) fn parse(file: &Path, sources: &SourceStore) -> Option<syntax::Parsed> {
    if let Some(parsed) = sources.take_rust_projection(file) {
        return parsed.map(|projection| projection.0);
    }
    let source = read_or_record(file, SourceLanguage::Rust, sources)?;
    sources.record_rust_parse();
    let syntax = syn::parse_file(&source);
    if let Err(error) = &syntax {
        sources.record_rust_parse_error_line(file, error.span().start().line);
    }
    sources.project_rust(file, syntax.as_ref());
    syntax.ok().as_ref().map(syntax::project)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
