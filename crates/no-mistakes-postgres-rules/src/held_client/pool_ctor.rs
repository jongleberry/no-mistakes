use super::model::{FileId, ProjectProjection};
use super::options::CompiledOptions;
use rustc_hash::FxHashSet;

pub(super) fn resolves_to_pool_ctor(
    project: &ProjectProjection,
    options: &CompiledOptions,
    from_file: FileId,
    specifier: &str,
    export_path: &str,
    target_file: Option<FileId>,
) -> bool {
    if options.is_pool_module(specifier) && matches!(export_path, "Pool" | "default.Pool") {
        return true;
    }
    let Some(next_file) = target_file else {
        return false;
    };
    let mut visited = FxHashSet::default();
    visited.insert((from_file, export_path.to_owned()));
    follow_pool_ctor(project, options, next_file, export_path, &mut visited)
}

fn follow_pool_ctor(
    project: &ProjectProjection,
    options: &CompiledOptions,
    file_id: FileId,
    export_name: &str,
    visited: &mut FxHashSet<(FileId, String)>,
) -> bool {
    if !visited.insert((file_id, export_name.to_owned())) {
        return false;
    }
    let file = project.file(file_id);
    let Some(export) = file.exports.iter().find(|e| e.exported == export_name) else {
        return false;
    };
    if let Some(spec) = &export.reexport_specifier {
        if options.is_pool_module(spec) && matches!(export.local.as_str(), "Pool" | "default.Pool")
        {
            return true;
        }
        if let Some(next_file) = export.reexport_file {
            return follow_pool_ctor(project, options, next_file, &export.local, visited);
        }
        return false;
    }
    let Some(import) = file.imports.get(export.local.as_str()) else {
        return false;
    };
    if options.is_pool_module(&import.specifier)
        && matches!(import.imported.as_str(), "Pool" | "default.Pool")
    {
        return true;
    }
    import
        .target_file
        .is_some_and(|next| follow_pool_ctor(project, options, next, &import.imported, visited))
}
