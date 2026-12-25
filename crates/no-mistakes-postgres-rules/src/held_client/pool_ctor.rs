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
    if options.is_pool_module(specifier) && options.is_constructor(export_path) {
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
        let from_package =
            |spec: &String| options.is_pool_module(spec) && options.is_constructor(export_name);
        return export_name != "default"
            && (file.star_packages.iter().any(from_package)
                || file
                    .star_reexports
                    .iter()
                    .any(|&star| follow_pool_ctor(project, options, star, export_name, visited)));
    };
    if let Some(spec) = &export.reexport_specifier {
        if options.is_pool_module(spec) && options.is_constructor(export.local.as_str()) {
            return true;
        }
        if let Some(next_file) = export.reexport_file {
            return follow_pool_ctor(project, options, next_file, &export.local, visited);
        }
        return false;
    }
    let local = export.local.as_str();
    let Some(import) = file
        .imports
        .get(local)
        .or_else(|| file.type_imports.get(local))
    else {
        return false;
    };
    if options.is_pool_module(&import.specifier) && options.is_constructor(import.imported.as_str())
    {
        return true;
    }
    import
        .target_file
        .is_some_and(|next| follow_pool_ctor(project, options, next, &import.imported, visited))
}
