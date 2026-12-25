//! Configured `{module, export}` entries matched against resolved call sites.
#[path = "entry_paths.rs"]
mod entry_paths;

use super::helpers::{is_relative_specifier, resolve_repo_export, ResolvedExportTarget};
use super::model::{CallSite, CallTarget, CallableKey, FileId, ProjectProjection};
pub(super) use entry_paths::PathIndex;
use entry_paths::{
    direct_imported_callee, import_target_file, resolve_relative_module, strip_module_ext,
};
use rustc_hash::{FxHashMap, FxHashSet};

pub(super) struct EntryMap<V> {
    repo: FxHashMap<CallableKey, V>,
    file_exports: FxHashMap<(FileId, String), V>,
    package: FxHashMap<(String, String), V>,
    unresolved_paths: FxHashMap<(String, String), V>,
    /// The checked sources of package entries, as the imports of the package resolve.
    definitions: FxHashMap<CallableKey, V>,
}

impl<V: Clone> EntryMap<V> {
    pub(super) fn build(
        project: &ProjectProjection,
        paths: &PathIndex<'_>,
        entries: &FxHashMap<(String, String), V>,
    ) -> Self {
        let mut repo = FxHashMap::default();
        let mut file_exports = FxHashMap::default();
        let mut package = FxHashMap::default();
        let mut unresolved_paths = FxHashMap::default();
        for ((module, export), value) in entries {
            let files = paths.resolve(module);
            if !files.is_empty() {
                for &file_id in files {
                    match resolve_repo_export(project, file_id, export, &mut FxHashSet::default()) {
                        Some(ResolvedExportTarget::Callable(k)) => {
                            repo.insert(k, value.clone());
                        }
                        Some(ResolvedExportTarget::Package(s, e)) => {
                            package.insert((s, e), value.clone());
                        }
                        Some(ResolvedExportTarget::FileExport(f, e)) => {
                            file_exports.insert((f, e), value.clone());
                        }
                        None => {
                            file_exports.insert((file_id, export.clone()), value.clone());
                        }
                    }
                }
            } else if !is_relative_specifier(module) {
                package.insert((module.clone(), export.clone()), value.clone());
                let key = (
                    strip_module_ext(module.trim_end_matches('/')).to_owned(),
                    export.clone(),
                );
                unresolved_paths.insert(key, value.clone());
            }
        }
        let definitions = definitions(project, &package, &mut file_exports);
        Self {
            repo,
            file_exports,
            package,
            unresolved_paths,
            definitions,
        }
    }

    /// The entry that configures the function `key` itself.
    pub(super) fn definition_value(&self, key: CallableKey) -> Option<&V> {
        self.repo.get(&key).or_else(|| self.definitions.get(&key))
    }

    pub(super) fn resolve(
        &self,
        project: &ProjectProjection,
        file_id: FileId,
        site: &CallSite,
    ) -> Option<&V> {
        let file = project.file(file_id);
        match &site.target {
            CallTarget::RepoCallable {
                callee,
                specifier,
                export_path,
                ..
            } => {
                // Also a package entry's source, reached by a relative import or
                // from its own file.
                if let Some(value) = self.definition_value(*callee) {
                    return Some(value);
                }
                let (spec, exp) = (specifier.as_deref()?, export_path.as_deref()?);
                self.resolve_import(project, file_id, spec, import_target_file(file, spec), exp)
            }
            CallTarget::PackageExport {
                specifier,
                export_path,
            } => self.resolve_import(
                project,
                file_id,
                specifier,
                import_target_file(file, specifier),
                export_path,
            ),
            CallTarget::Unknown => {
                let (import, export_name) = direct_imported_callee(file, &site.callee_expr)?;
                self.resolve_import(
                    project,
                    file_id,
                    &import.specifier,
                    import.target_file,
                    export_name,
                )
            }
        }
    }

    fn resolve_import(
        &self,
        project: &ProjectProjection,
        file_id: FileId,
        specifier: &str,
        target_file: Option<FileId>,
        export_name: &str,
    ) -> Option<&V> {
        if !is_relative_specifier(specifier) {
            if let Some(v) = self
                .package
                .get(&(specifier.to_owned(), export_name.to_owned()))
            {
                return Some(v);
            }
        }
        if let Some(target) = target_file {
            let mut seen = FxHashSet::default();
            return match resolve_repo_export(project, target, export_name, &mut seen) {
                Some(ResolvedExportTarget::Callable(key)) => self.definition_value(key),
                Some(ResolvedExportTarget::Package(spec, exp)) => self.package.get(&(spec, exp)),
                Some(ResolvedExportTarget::FileExport(f, e)) => self.file_exports.get(&(f, e)),
                None => self.file_exports.get(&(target, export_name.to_owned())),
            };
        }
        if specifier.starts_with("./") || specifier.starts_with("../") {
            let resolved = resolve_relative_module(&project.file(file_id).path, specifier);
            return self
                .unresolved_paths
                .get(&(resolved, export_name.to_owned()));
        }
        None
    }
}

fn definitions<V: Clone>(
    project: &ProjectProjection,
    package: &FxHashMap<(String, String), V>,
    file_exports: &mut FxHashMap<(FileId, String), V>,
) -> FxHashMap<CallableKey, V> {
    let mut found = FxHashMap::default();
    for ((module, export), value) in package {
        let targets: FxHashSet<FileId> = project
            .files
            .iter()
            .flat_map(|file| file.imports.values())
            .filter(|import| import.specifier == *module)
            .filter_map(|import| import.target_file)
            .collect();
        for target in targets {
            let mut seen = FxHashSet::default();
            match resolve_repo_export(project, target, export, &mut seen) {
                Some(ResolvedExportTarget::Callable(key)) => {
                    found.insert(key, value.clone());
                }
                Some(ResolvedExportTarget::FileExport(f, e)) => {
                    file_exports.insert((f, e), value.clone());
                }
                _ => {}
            }
        }
    }
    found
}
