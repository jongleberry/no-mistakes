use super::model::{ArgExpr, CallSite, CallTarget, CallableKey, FileId, ProjectProjection};
use super::options::{CompiledOptions, CompiledTransactionFactory, TransactionHelperSlots};
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ResolvedExportTarget {
    Callable(CallableKey),
    Package(String, String),
}

struct EntryMap<V> {
    repo: FxHashMap<CallableKey, V>,
    package: FxHashMap<(String, String), V>,
}

impl<V: Clone> EntryMap<V> {
    fn build(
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
        Self { repo, package }
    }

    fn resolve(&self, project: &ProjectProjection, file_id: FileId, site: &CallSite) -> Option<&V> {
        match &site.target {
            CallTarget::RepoCallable {
                callee,
                specifier,
                export_path,
                ..
            } => {
                if let Some(value) = self.repo.get(callee) {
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
                    ResolvedExportTarget::Callable(key) => self.repo.get(&key),
                    ResolvedExportTarget::Package(spec, exp) => self.package.get(&(spec, exp)),
                }
            }
            CallTarget::Unknown => None,
        }
    }
}

pub(super) struct HelperResolver {
    helpers: EntryMap<TransactionHelperSlots>,
    factories: EntryMap<CompiledTransactionFactory>,
}

impl HelperResolver {
    pub(super) fn build(project: &ProjectProjection, options: &CompiledOptions) -> Self {
        let path_to_file: FxHashMap<&str, FileId> = project
            .files
            .iter()
            .enumerate()
            .map(|(idx, f)| (f.path.as_str(), FileId(idx as u32)))
            .collect();
        Self {
            helpers: EntryMap::build(project, &path_to_file, &options.transaction_helpers),
            factories: EntryMap::build(project, &path_to_file, &options.transaction_factories),
        }
    }

    pub(super) fn resolve(
        &self,
        project: &ProjectProjection,
        file_id: FileId,
        site: &CallSite,
    ) -> Option<TransactionHelperSlots> {
        self.helpers.resolve(project, file_id, site).copied()
    }

    pub(super) fn resolve_factory(
        &self,
        project: &ProjectProjection,
        file_id: FileId,
        site: &CallSite,
    ) -> Option<&CompiledTransactionFactory> {
        self.factories.resolve(project, file_id, site)
    }
}

fn is_relative_specifier(spec: &str) -> bool {
    spec.starts_with("./") || spec.starts_with("../") || spec.starts_with('/')
}

fn resolve_repo_export(
    project: &ProjectProjection,
    file_id: FileId,
    export_name: &str,
    visited: &mut FxHashSet<(FileId, String)>,
) -> Option<ResolvedExportTarget> {
    if !visited.insert((file_id, format!("export:{export_name}"))) {
        return None;
    }
    let file = project.file(file_id);
    if let Some(export) = file.exports.iter().find(|e| e.exported == export_name) {
        if let Some(reexport_file) = export.reexport_file {
            return resolve_repo_export(project, reexport_file, &export.local, visited);
        }
        if let Some(spec) = &export.reexport_specifier {
            return (!is_relative_specifier(spec))
                .then(|| ResolvedExportTarget::Package(spec.clone(), export.local.clone()));
        }
        return resolve_module_callable(project, file_id, &export.local, visited);
    }
    if export_name == "default" || file.star_reexports.is_empty() {
        return None;
    }
    let mut matched: Option<ResolvedExportTarget> = None;
    for &star_file in &file.star_reexports {
        let mut branch_visited = visited.clone();
        if let Some(target) =
            resolve_repo_export(project, star_file, export_name, &mut branch_visited)
        {
            if matched.as_ref().is_some_and(|prev| prev != &target) {
                return None;
            }
            matched = Some(target);
        }
    }
    matched
}

pub(super) fn resolve_module_callable(
    project: &ProjectProjection,
    file_id: FileId,
    local_name: &str,
    visited: &mut FxHashSet<(FileId, String)>,
) -> Option<ResolvedExportTarget> {
    if !visited.insert((file_id, format!("local:{local_name}"))) {
        return None;
    }
    let file = project.file(file_id);
    if let Some(&callable_id) = file.module_callables.get(local_name) {
        return Some(ResolvedExportTarget::Callable(CallableKey {
            file: file_id,
            callable_id,
        }));
    }
    if let Some(import) = file.imports.get(local_name) {
        if let Some(next_file) = import.target_file {
            return resolve_repo_export(project, next_file, &import.imported, visited);
        }
        return (!is_relative_specifier(&import.specifier)).then(|| {
            ResolvedExportTarget::Package(import.specifier.clone(), import.imported.clone())
        });
    }
    let alias = file
        .local_aliases
        .iter()
        .find(|a| a.scope == 0 && a.name == local_name)?;
    match &alias.target {
        ArgExpr::Callable(id) => Some(ResolvedExportTarget::Callable(CallableKey {
            file: file_id,
            callable_id: *id,
        })),
        ArgExpr::Local { scope: 0, name } => {
            resolve_module_callable(project, file_id, name, visited)
        }
        _ => None,
    }
}
