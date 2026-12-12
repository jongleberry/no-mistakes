use super::model::{
    ArgExpr, CallSite, CallTarget, FileId, FileProjection, ImportKind, ProjectProjection,
};
use super::options::CompiledOptions;
use rustc_hash::FxHashSet;

pub(super) fn is_direct_external_call(
    project: &ProjectProjection,
    options: &CompiledOptions,
    file_id: FileId,
    site: &CallSite,
) -> bool {
    if matches!(&site.target, CallTarget::PackageExport { specifier, .. } if options.is_external_module(specifier))
    {
        return true;
    }
    if is_global_fetch(project.file(file_id), site) {
        return true;
    }
    matches!(&site.callee_expr, ArgExpr::Member(receiver, _) if expr_is_external_receiver(project, options, file_id, receiver, &mut FxHashSet::default()))
}

fn is_global_fetch(file: &FileProjection, site: &CallSite) -> bool {
    match &site.callee_expr {
        ArgExpr::Local { scope: 0, name } if name == "fetch" => {
            site.target == CallTarget::Unknown && is_unshadowed_global(file, "fetch")
        }
        ArgExpr::Member(inner, prop) if prop == "fetch" => {
            matches!(inner.as_ref(), ArgExpr::Local { scope: 0, name } if name == "globalThis")
                && is_unshadowed_global(file, "globalThis")
        }
        _ => false,
    }
}

fn is_unshadowed_global(file: &FileProjection, name: &str) -> bool {
    !file.imports.contains_key(name)
        && !file.module_callables.contains_key(name)
        && !file
            .local_aliases
            .iter()
            .any(|a| a.scope == 0 && a.name == name)
        && !file
            .binding_constructs
            .iter()
            .any(|b| b.scope == 0 && b.name == name)
}

fn binding_construct_is_external(
    file: &FileProjection,
    options: &CompiledOptions,
    scope: usize,
    name: &str,
) -> bool {
    file.binding_constructs.iter().any(|bc| {
        bc.scope == scope && bc.name == name && options.is_external_module(&bc.construct.specifier)
    })
}

fn call_is_external_package(file: &FileProjection, options: &CompiledOptions, offset: u32) -> bool {
    file.call_sites.iter().find(|s| s.offset == offset).is_some_and(|s| {
        matches!(&s.target, CallTarget::PackageExport { specifier, .. } if options.is_external_module(specifier))
    })
}

fn member_is_external_receiver(
    project: &ProjectProjection,
    options: &CompiledOptions,
    file_id: FileId,
    inner: &ArgExpr,
    prop: &str,
    visited: &mut FxHashSet<(FileId, usize, String)>,
) -> bool {
    if let ArgExpr::Local { scope: 0, name } = inner {
        if let Some(imp) = project.file(file_id).imports.get(name.as_str()) {
            if imp.kind == ImportKind::Namespace {
                if imp.target_file.is_none() && options.is_external_module(&imp.specifier) {
                    return true;
                }
                if let Some(target) = imp.target_file {
                    return export_is_external(
                        project,
                        options,
                        target,
                        prop,
                        &mut FxHashSet::default(),
                    );
                }
            }
        }
    }
    expr_is_external_receiver(project, options, file_id, inner, visited)
}

fn expr_is_external_receiver(
    project: &ProjectProjection,
    options: &CompiledOptions,
    file_id: FileId,
    expr: &ArgExpr,
    visited: &mut FxHashSet<(FileId, usize, String)>,
) -> bool {
    match expr {
        ArgExpr::Member(inner, prop) => {
            member_is_external_receiver(project, options, file_id, inner, prop, visited)
        }
        ArgExpr::Local { scope, name } => {
            if !visited.insert((file_id, *scope, name.clone())) {
                return false;
            }
            let file = project.file(file_id);
            if binding_construct_is_external(file, options, *scope, name)
                || (*scope == 0
                    && module_binding_is_external(
                        project,
                        options,
                        file_id,
                        name,
                        &mut FxHashSet::default(),
                    ))
            {
                return true;
            }
            file.local_aliases
                .iter()
                .find(|a| a.scope == *scope && a.name == *name)
                .is_some_and(|a| {
                    expr_is_external_receiver(project, options, file_id, &a.target, visited)
                })
        }
        ArgExpr::Call(offset) => call_is_external_package(project.file(file_id), options, *offset),
        ArgExpr::Array | ArgExpr::Object(_) | ArgExpr::Callable(_) | ArgExpr::Unknown => false,
    }
}

fn module_binding_is_external(
    project: &ProjectProjection,
    options: &CompiledOptions,
    file_id: FileId,
    name: &str,
    visited: &mut FxHashSet<(FileId, String)>,
) -> bool {
    if !visited.insert((file_id, format!("local:{name}"))) {
        return false;
    }
    let file = project.file(file_id);
    if binding_construct_is_external(file, options, 0, name) {
        return true;
    }
    if let Some(imp) = file.imports.get(name) {
        if imp.target_file.is_none() && options.is_external_module(&imp.specifier) {
            return true;
        }
        if imp.kind != ImportKind::Namespace {
            if let Some(target) = imp.target_file {
                return export_is_external(project, options, target, &imp.imported, visited);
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
            module_binding_is_external(project, options, file_id, t, visited)
        }
        ArgExpr::Call(offset) => call_is_external_package(file, options, *offset),
        _ => false,
    }
}

fn export_is_external(
    project: &ProjectProjection,
    options: &CompiledOptions,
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
            return export_is_external(project, options, reexport_file, &export.local, visited);
        }
        if let Some(spec) = export.reexport_specifier.as_deref() {
            return options.is_external_module(spec);
        }
        return module_binding_is_external(project, options, file_id, &export.local, visited);
    }
    export_name != "default"
        && file.star_reexports.iter().any(|&star| {
            export_is_external(project, options, star, export_name, &mut visited.clone())
        })
}
