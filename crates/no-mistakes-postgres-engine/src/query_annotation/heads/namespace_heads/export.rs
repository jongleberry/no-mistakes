//! Bounded exact runtime export walk over request-prepared file facts.
use super::Pending;
use crate::query_annotation::heads::host::{source_failed, FailedSqlSources, HeadHost};
use crate::query_annotation::HeadProof;
use no_mistakes_ts_facts::module_facts::{ModuleBinding, TypeScriptModuleFacts};
use std::path::{Path, PathBuf};

pub(in crate::query_annotation::heads) fn project(
    files: &impl HeadHost,
    resolve: &dyn Fn(&str, &Path) -> Option<PathBuf>,
    from: &Path,
    pending: &Pending,
) -> (Option<HeadProof>, FailedSqlSources) {
    let mut failed = FailedSqlSources::new();
    let proof = resolve(&pending.specifier, from).and_then(|target| {
        export(
            files,
            resolve,
            &target,
            &pending.exported,
            &mut Vec::new(),
            &mut failed,
        )
    });
    (proof, failed)
}

fn export(
    files: &impl HeadHost,
    resolve: &dyn Fn(&str, &Path) -> Option<PathBuf>,
    file: &Path,
    name: &str,
    visited: &mut Vec<(PathBuf, String)>,
    failed: &mut FailedSqlSources,
) -> Option<HeadProof> {
    let step = (file.to_path_buf(), name.to_string());
    if visited.len() >= 8 || visited.contains(&step) {
        return None;
    }
    visited.push(step);
    let module = module(files, file, failed)?;
    let mut exports = module.exports.iter().filter(|value| value.exported == name);
    let value = exports.next()?;
    if exports.next().is_some() || value.type_only {
        return None;
    }
    if let Some(specifier) = &value.specifier {
        let target = resolve(specifier, file)?;
        return export(files, resolve, &target, &value.local, visited, failed);
    }
    let mut bindings = module.bindings.iter().filter(|binding| {
        binding.name == value.local
            && binding.runtime
            && module
                .scopes
                .iter()
                .any(|scope| scope.id == binding.scope_id && scope.parent_id.is_none())
    });
    let binding = bindings.next()?;
    if bindings.next().is_some() {
        return None;
    }
    if binding.imported {
        return imported(files, resolve, file, module, binding, visited, failed);
    }
    files.get(file)?.heads?.exported_helpers.get(name).copied()
}

fn imported(
    files: &impl HeadHost,
    resolve: &dyn Fn(&str, &Path) -> Option<PathBuf>,
    file: &Path,
    module: &TypeScriptModuleFacts,
    binding: &ModuleBinding,
    visited: &mut Vec<(PathBuf, String)>,
    failed: &mut FailedSqlSources,
) -> Option<HeadProof> {
    let mut imports = module
        .imports
        .iter()
        .filter(|import| !import.type_only)
        .flat_map(|import| import.bindings.iter().map(move |entry| (import, entry)))
        .filter(|(_, entry)| {
            entry.binding_id == binding.id
                && !entry.type_only
                && entry.kind != "namespace"
                && entry.imported != "*"
        });
    let (import, entry) = imports.next()?;
    if imports.next().is_some() {
        return None;
    }
    let target = resolve(&import.specifier, file)?;
    export(files, resolve, &target, &entry.imported, visited, failed)
}

fn module<'a>(
    files: &'a impl HeadHost,
    file: &Path,
    failed: &mut FailedSqlSources,
) -> Option<&'a TypeScriptModuleFacts> {
    let facts = files.get(file)?;
    if source_failed(files, file) {
        failed.insert(file.to_path_buf());
        return None;
    }
    let module = facts.module?;
    module.diagnostics.is_empty().then_some(module)
}
