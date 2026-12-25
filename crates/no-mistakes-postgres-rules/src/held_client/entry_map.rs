//! Configured `{module, export}` entries matched against resolved call sites.
use super::helpers::{is_relative_specifier, resolve_repo_export, ResolvedExportTarget};
use super::model::{CallSite, CallTarget, CallableKey, FileId, ProjectProjection};
use rustc_hash::{FxHashMap, FxHashSet};

pub(super) struct EntryMap<V> {
    repo: FxHashMap<CallableKey, V>,
    package: FxHashMap<(String, String), V>,
    /// The checked sources of package entries, as the imports of the package resolve.
    definitions: FxHashMap<CallableKey, V>,
}

impl<V: Clone> EntryMap<V> {
    pub(super) fn build(
        project: &ProjectProjection,
        path_to_file: &FxHashMap<&str, FileId>,
        entries: &FxHashMap<(String, String), V>,
    ) -> Self {
        let mut repo = FxHashMap::default();
        let mut package = FxHashMap::default();
        for ((module, export), value) in entries {
            if let Some(&file_id) = path_to_file.get(module.as_str()) {
                match resolve_repo_export(project, file_id, export, &mut FxHashSet::default()) {
                    Some(ResolvedExportTarget::Callable(k)) => _ = repo.insert(k, value.clone()),
                    Some(ResolvedExportTarget::Package(s, e)) => {
                        package.insert((s, e), value.clone());
                    }
                    None => {}
                }
            } else if !is_relative_specifier(module) {
                package.insert((module.clone(), export.clone()), value.clone());
            }
        }
        let definitions = definitions(project, &package);
        Self {
            repo,
            package,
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
        match &site.target {
            CallTarget::RepoCallable {
                callee,
                specifier,
                export_path,
                ..
            } => {
                // The function itself may be configured, whatever path reached it. A call
                // in its own file has no specifier.
                if let Some(value) = self.definition_value(*callee) {
                    return Some(value);
                }
                let (spec, exp) = (specifier.as_deref()?, export_path.as_deref()?);
                (!is_relative_specifier(spec))
                    .then(|| self.package.get(&(spec.to_owned(), exp.to_owned())))
                    .flatten()
            }
            CallTarget::PackageExport {
                specifier,
                export_path,
            } => {
                if !is_relative_specifier(specifier) {
                    if let Some(v) = self.package.get(&(specifier.clone(), export_path.clone())) {
                        return Some(v);
                    }
                }
                let file = project.file(file_id);
                let target_file = file
                    .imports
                    .values()
                    .find(|imp| imp.specifier == *specifier)?
                    .target_file?;
                let mut seen = FxHashSet::default();
                match resolve_repo_export(project, target_file, export_path, &mut seen)? {
                    ResolvedExportTarget::Callable(key) => self.definition_value(key),
                    ResolvedExportTarget::Package(spec, exp) => self.package.get(&(spec, exp)),
                }
            }
            CallTarget::Unknown => None,
        }
    }
}

fn definitions<V: Clone>(
    project: &ProjectProjection,
    package: &FxHashMap<(String, String), V>,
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
            if let Some(ResolvedExportTarget::Callable(key)) =
                resolve_repo_export(project, target, export, &mut seen)
            {
                found.insert(key, value.clone());
            }
        }
    }
    found
}

pub(super) fn paths_to_files(project: &ProjectProjection) -> FxHashMap<&str, FileId> {
    project
        .files
        .iter()
        .enumerate()
        .map(|(idx, f)| (f.path.as_str(), FileId(idx as u32)))
        .collect()
}
