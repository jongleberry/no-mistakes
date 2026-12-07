use super::model::{CallSite, CallTarget, FileId, ProjectProjection};
use super::options::{CompiledOptions, TransactionHelperSlots};
use rustc_hash::FxHashSet;

pub(super) fn resolve_transaction_helper(
    project: &ProjectProjection,
    options: &CompiledOptions,
    file_id: FileId,
    site: &CallSite,
) -> Option<TransactionHelperSlots> {
    match &site.target {
        CallTarget::PackageExport {
            specifier,
            export_path,
        } => {
            if let Some(slots) = options.lookup_transaction_helper(specifier, export_path) {
                return Some(slots);
            }
            follow_via_import(project, options, file_id, specifier, export_path)
        }
        CallTarget::RepoCallable {
            callee,
            specifier,
            export_path,
            target_export,
        } => {
            if let (Some(spec), Some(exp)) = (specifier.as_deref(), export_path.as_deref()) {
                if let Some(slots) = options.lookup_transaction_helper(spec, exp) {
                    return Some(slots);
                }
            }
            if let Some(exp) = target_export.as_deref() {
                let target_path = &project.file(callee.file).path;
                if let Some(slots) = options.lookup_transaction_helper(target_path, exp) {
                    return Some(slots);
                }
            }
            None
        }
        CallTarget::Unknown => None,
    }
}

fn follow_via_import(
    project: &ProjectProjection,
    options: &CompiledOptions,
    from_file: FileId,
    specifier: &str,
    export_path: &str,
) -> Option<TransactionHelperSlots> {
    let import = project
        .file(from_file)
        .imports
        .values()
        .find(|imp| imp.specifier == specifier)?;
    let target_file = import.target_file?;
    let mut visited = FxHashSet::default();
    follow_export_helper(project, options, target_file, export_path, &mut visited)
}

fn follow_export_helper(
    project: &ProjectProjection,
    options: &CompiledOptions,
    file_id: FileId,
    export_name: &str,
    visited: &mut FxHashSet<(FileId, String)>,
) -> Option<TransactionHelperSlots> {
    if !visited.insert((file_id, export_name.to_owned())) {
        return None;
    }
    let file = project.file(file_id);
    if let Some(slots) = options.lookup_transaction_helper(&file.path, export_name) {
        return Some(slots);
    }
    let export = file.exports.iter().find(|e| e.exported == export_name)?;
    if let Some(spec) = &export.reexport_specifier {
        if let Some(slots) = options.lookup_transaction_helper(spec, &export.local) {
            return Some(slots);
        }
        if let Some(next) = export.reexport_file {
            return follow_export_helper(project, options, next, &export.local, visited);
        }
        return None;
    }
    let import = file.imports.get(export.local.as_str())?;
    if let Some(slots) = options.lookup_transaction_helper(&import.specifier, &import.imported) {
        return Some(slots);
    }
    let next = import.target_file?;
    follow_export_helper(project, options, next, &import.imported, visited)
}
