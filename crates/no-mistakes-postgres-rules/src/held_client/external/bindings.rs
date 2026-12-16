use super::{
    binding_construct_is_external, call_is_external_package, ArgExpr, FileId, FxHashSet,
    ImportKind, ProjectProjection,
};

pub(super) fn module_binding_is_external(
    project: &ProjectProjection,
    is_external: &dyn Fn(&str) -> bool,
    file_id: FileId,
    name: &str,
    visited: &mut FxHashSet<(FileId, String)>,
) -> bool {
    if !visited.insert((file_id, format!("local:{name}"))) {
        return false;
    }
    let file = project.file(file_id);
    if binding_construct_is_external(file, is_external, 0, name) {
        return true;
    }
    if let Some(imp) = file.imports.get(name) {
        if imp.target_file.is_none() && is_external(&imp.specifier) {
            return true;
        }
        if imp.kind != ImportKind::Namespace {
            if let Some(target) = imp.target_file {
                return export_is_external(project, is_external, target, &imp.imported, visited);
            }
        }
    }
    let Some(alias) = file
        .local_aliases
        .iter()
        .find(|a| a.scope == 0 && a.name == name)
    else {
        return false;
    };
    match &alias.target {
        ArgExpr::Local { scope: 0, name: t } => {
            module_binding_is_external(project, is_external, file_id, t, visited)
        }
        ArgExpr::Call(offset) => call_is_external_package(file, is_external, *offset),
        _ => false,
    }
}

pub(super) fn export_is_external(
    project: &ProjectProjection,
    is_external: &dyn Fn(&str) -> bool,
    file_id: FileId,
    export_name: &str,
    visited: &mut FxHashSet<(FileId, String)>,
) -> bool {
    if !visited.insert((file_id, format!("export:{export_name}"))) {
        return false;
    }
    let file = project.file(file_id);
    if let Some(export) = file.exports.iter().find(|e| e.exported == export_name) {
        if let Some(reexport_file) = export.reexport_file {
            return export_is_external(project, is_external, reexport_file, &export.local, visited);
        }
        if let Some(spec) = export.reexport_specifier.as_deref() {
            return is_external(spec);
        }
        return module_binding_is_external(project, is_external, file_id, &export.local, visited);
    }
    export_name != "default"
        && file.star_reexports.iter().any(|&star| {
            export_is_external(
                project,
                is_external,
                star,
                export_name,
                &mut visited.clone(),
            )
        })
}
