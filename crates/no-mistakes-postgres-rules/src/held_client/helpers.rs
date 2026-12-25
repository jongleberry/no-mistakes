use super::entry_map::{EntryMap, PathIndex};
use super::model::{ArgExpr, CallSite, CallableKey, FileId, ProjectProjection};
use super::options::{CompiledOptions, CompiledTransactionFactory, TransactionHelperSlots};
use rustc_hash::FxHashSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ResolvedExportTarget {
    Callable(CallableKey),
    Package(String, String),
    FileExport(FileId, String),
}

pub(super) struct HelperResolver {
    helpers: EntryMap<TransactionHelperSlots>,
    factories: EntryMap<CompiledTransactionFactory>,
}

impl HelperResolver {
    pub(super) fn build(project: &ProjectProjection, options: &CompiledOptions) -> Self {
        let paths = PathIndex::build(project);
        Self {
            helpers: EntryMap::build(project, &paths, &options.transaction_helpers),
            factories: EntryMap::build(project, &paths, &options.transaction_factories),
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

    /// Whether `site` is a configured helper running the callback it was given.
    pub(super) fn runs_own_callback(
        &self,
        project: &ProjectProjection,
        file: FileId,
        site: &CallSite,
    ) -> bool {
        let (Some(caller_id), ArgExpr::Local { scope, name }) = (site.caller_id, &site.callee_expr)
        else {
            return false;
        };
        let key = CallableKey {
            file,
            callable_id: caller_id,
        };
        self.helpers.definition_value(key).is_some_and(|slots| {
            project.file(file).parameters.iter().any(|param| {
                param.owner == caller_id
                    && param.index == slots.callback_argument
                    && param.scope == *scope
                    && param.name == *name
            })
        })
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

pub(super) fn is_relative_specifier(spec: &str) -> bool {
    spec.starts_with("./") || spec.starts_with("../") || spec.starts_with('/')
}

pub(super) fn resolve_repo_export(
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
            return Some(if is_relative_specifier(spec) {
                ResolvedExportTarget::FileExport(file_id, export.exported.clone())
            } else {
                ResolvedExportTarget::Package(spec.clone(), export.local.clone())
            });
        }
        return resolve_module_callable(project, file_id, &export.local, visited).or_else(|| {
            Some(ResolvedExportTarget::FileExport(
                file_id,
                export.exported.clone(),
            ))
        });
    }
    if export_name == "default" {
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
    if matched.is_some() || file.star_packages.is_empty() {
        return matched;
    }
    if file.star_reexports.is_empty()
        && file.star_packages.len() == 1
        && !is_relative_specifier(&file.star_packages[0])
    {
        return Some(ResolvedExportTarget::Package(
            file.star_packages[0].clone(),
            export_name.to_owned(),
        ));
    }
    Some(ResolvedExportTarget::FileExport(
        file_id,
        export_name.to_owned(),
    ))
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
