use super::model::{ArgExpr, CallSite, CallTarget, CallableKey, FileId, ProjectProjection};
use super::options::{CompiledOptions, TransactionHelperSlots};
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Debug, Clone, PartialEq, Eq)]
enum ResolvedExportTarget {
    Callable(CallableKey),
    Package(String, String),
}

pub(super) struct HelperResolver {
    repo_helpers: FxHashMap<CallableKey, TransactionHelperSlots>,
    package_helpers: FxHashMap<(String, String), TransactionHelperSlots>,
}

impl HelperResolver {
    pub(super) fn build(project: &ProjectProjection, options: &CompiledOptions) -> Self {
        let mut path_to_file: FxHashMap<&str, FileId> = FxHashMap::default();
        for (idx, file) in project.files.iter().enumerate() {
            path_to_file.insert(file.path.as_str(), FileId(idx as u32));
        }
        let mut repo_helpers = FxHashMap::default();
        let mut package_helpers = FxHashMap::default();
        for ((module, export), &slots) in &options.transaction_helpers {
            if let Some(&file_id) = path_to_file.get(module.as_str()) {
                match resolve_repo_export(project, file_id, export, &mut FxHashSet::default()) {
                    Some(ResolvedExportTarget::Callable(key)) => {
                        repo_helpers.insert(key, slots);
                    }
                    Some(ResolvedExportTarget::Package(spec, exp)) => {
                        package_helpers.insert((spec, exp), slots);
                    }
                    None => {}
                }
            } else if !is_relative_specifier(module) {
                package_helpers.insert((module.clone(), export.clone()), slots);
            }
        }
        Self {
            repo_helpers,
            package_helpers,
        }
    }

    pub(super) fn resolve(
        &self,
        project: &ProjectProjection,
        file_id: FileId,
        site: &CallSite,
    ) -> Option<TransactionHelperSlots> {
        match &site.target {
            CallTarget::RepoCallable {
                callee,
                specifier,
                export_path,
                ..
            } => {
                if let Some(&slots) = self.repo_helpers.get(callee) {
                    return Some(slots);
                }
                if let (Some(spec), Some(exp)) = (specifier.as_deref(), export_path.as_deref()) {
                    if !is_relative_specifier(spec) {
                        return self
                            .package_helpers
                            .get(&(spec.to_owned(), exp.to_owned()))
                            .copied();
                    }
                }
                None
            }
            CallTarget::PackageExport {
                specifier,
                export_path,
            } => {
                if !is_relative_specifier(specifier) {
                    if let Some(&slots) = self
                        .package_helpers
                        .get(&(specifier.clone(), export_path.clone()))
                    {
                        return Some(slots);
                    }
                }
                let import = project
                    .file(file_id)
                    .imports
                    .values()
                    .find(|imp| imp.specifier == *specifier)?;
                let target_file = import.target_file?;
                match resolve_repo_export(
                    project,
                    target_file,
                    export_path,
                    &mut FxHashSet::default(),
                )? {
                    ResolvedExportTarget::Callable(key) => self.repo_helpers.get(&key).copied(),
                    ResolvedExportTarget::Package(spec, exp) => {
                        self.package_helpers.get(&(spec, exp)).copied()
                    }
                }
            }
            CallTarget::Unknown => None,
        }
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
            if !is_relative_specifier(spec) {
                return Some(ResolvedExportTarget::Package(
                    spec.clone(),
                    export.local.clone(),
                ));
            }
            return None;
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

fn resolve_module_callable(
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
        if !is_relative_specifier(&import.specifier) {
            return Some(ResolvedExportTarget::Package(
                import.specifier.clone(),
                import.imported.clone(),
            ));
        }
        return None;
    }
    if let Some(alias) = file
        .local_aliases
        .iter()
        .find(|a| a.scope == 0 && a.name == local_name)
    {
        match &alias.target {
            ArgExpr::Callable(id) => {
                return Some(ResolvedExportTarget::Callable(CallableKey {
                    file: file_id,
                    callable_id: *id,
                }));
            }
            ArgExpr::Local { scope: 0, name } => {
                return resolve_module_callable(project, file_id, name, visited);
            }
            _ => {}
        }
    }
    None
}
