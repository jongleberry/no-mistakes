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
    is_global_fetch(project.file(file_id), site)
        || is_module_external_call(project, file_id, site, &|module| {
            options.is_external_module(module)
        })
}

pub(super) fn allowed_external_calls<'a>(
    project: &'a ProjectProjection,
    options: &'a CompiledOptions,
    file_id: FileId,
    site: &'a CallSite,
) -> impl Iterator<Item = usize> + 'a {
    options
        .exempt_external_modules
        .iter()
        .enumerate()
        .filter_map(move |(index, module)| {
            let module = module.as_deref()?;
            is_module_external_call(project, file_id, site, &|candidate| candidate == module)
                .then_some(index)
        })
}

fn is_module_external_call(
    project: &ProjectProjection,
    file_id: FileId,
    site: &CallSite,
    is_external: &dyn Fn(&str) -> bool,
) -> bool {
    matches!(&site.target, CallTarget::PackageExport { specifier, .. } if is_external(specifier))
        || matches!(&site.callee_expr, ArgExpr::Member(receiver, _) if expr_is_external_receiver(project, is_external, file_id, receiver, &mut FxHashSet::default()))
}

mod bindings;
mod globals;
use bindings::{export_is_external, module_binding_is_external};
use globals::is_global_fetch;

fn binding_construct_is_external(
    file: &FileProjection,
    is_external: &dyn Fn(&str) -> bool,
    scope: usize,
    name: &str,
) -> bool {
    file.binding_constructs
        .iter()
        .any(|bc| bc.scope == scope && bc.name == name && is_external(&bc.construct.specifier))
}

fn call_is_external_package(
    file: &FileProjection,
    is_external: &dyn Fn(&str) -> bool,
    offset: u32,
) -> bool {
    file.call_sites.iter().find(|s| s.offset == offset).is_some_and(|s| {
        matches!(&s.target, CallTarget::PackageExport { specifier, .. } if is_external(specifier))
    })
}

fn member_is_external_receiver(
    project: &ProjectProjection,
    is_external: &dyn Fn(&str) -> bool,
    file_id: FileId,
    inner: &ArgExpr,
    prop: &str,
    visited: &mut FxHashSet<(FileId, usize, String)>,
) -> bool {
    if let ArgExpr::Local { scope: 0, name } = inner {
        if let Some(imp) = project.file(file_id).imports.get(name.as_str()) {
            if imp.kind == ImportKind::Namespace {
                if imp.target_file.is_none() && is_external(&imp.specifier) {
                    return true;
                }
                if let Some(target) = imp.target_file {
                    return export_is_external(
                        project,
                        is_external,
                        target,
                        prop,
                        &mut FxHashSet::default(),
                    );
                }
            }
        }
    }
    expr_is_external_receiver(project, is_external, file_id, inner, visited)
}

fn expr_is_external_receiver(
    project: &ProjectProjection,
    is_external: &dyn Fn(&str) -> bool,
    file_id: FileId,
    expr: &ArgExpr,
    visited: &mut FxHashSet<(FileId, usize, String)>,
) -> bool {
    match expr {
        ArgExpr::Member(inner, prop) => {
            member_is_external_receiver(project, is_external, file_id, inner, prop, visited)
        }
        ArgExpr::Local { scope, name } => {
            if !visited.insert((file_id, *scope, name.clone())) {
                return false;
            }
            let file = project.file(file_id);
            if binding_construct_is_external(file, is_external, *scope, name)
                || (*scope == 0
                    && module_binding_is_external(
                        project,
                        is_external,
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
                    expr_is_external_receiver(project, is_external, file_id, &a.target, visited)
                })
        }
        ArgExpr::Call(offset) => {
            call_is_external_package(project.file(file_id), is_external, *offset)
        }
        ArgExpr::Array | ArgExpr::Object(_) | ArgExpr::Callable(_) | ArgExpr::Unknown => false,
    }
}
