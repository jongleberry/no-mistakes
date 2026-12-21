use super::{
    binding_construct_is_external, call_is_external_package, member_is_external_receiver, ArgExpr,
    ExternalMatcher, FileId, FxHashSet, ImportKind, ProjectProjection,
};

pub(super) fn module_binding_is_external(
    project: &ProjectProjection,
    matcher: ExternalMatcher<'_>,
    file_id: FileId,
    name: &str,
    visited: &mut FxHashSet<(FileId, String)>,
) -> bool {
    if !visited.insert((file_id, format!("local:{name}"))) {
        return false;
    }
    let file = project.file(file_id);
    if binding_construct_is_external(file, matcher, 0, name) {
        return true;
    }
    if let Some(imp) = file.imports.get(name) {
        let export_name = (imp.kind == ImportKind::Named).then_some(imp.imported.as_str());
        if imp.target_file.is_none() && matcher.matches_package(&imp.specifier, export_name) {
            return true;
        }
        if imp.kind != ImportKind::Namespace {
            if let Some(target) = imp.target_file {
                return export_is_external(project, matcher, target, &imp.imported, visited);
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
            module_binding_is_external(project, matcher, file_id, t, visited)
        }
        ArgExpr::Member(inner, prop) => member_is_external_receiver(
            project,
            matcher,
            file_id,
            inner,
            prop,
            &mut FxHashSet::default(),
        ),
        ArgExpr::Call(offset) => call_is_external_package(project, file_id, matcher, *offset),
        _ => false,
    }
}

pub(super) fn export_is_external(
    project: &ProjectProjection,
    matcher: ExternalMatcher<'_>,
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
            return export_is_external(project, matcher, reexport_file, &export.local, visited);
        }
        if let Some(spec) = export.reexport_specifier.as_deref() {
            return matcher.matches_package(spec, Some(export.local.as_str()));
        }
        return module_binding_is_external(project, matcher, file_id, &export.local, visited);
    }
    export_name != "default"
        && file.star_reexports.iter().any(|&star| {
            export_is_external(project, matcher, star, export_name, &mut visited.clone())
        })
}

pub(super) fn returns_bun_redis(project: &ProjectProjection, target: &super::CallTarget) -> bool {
    use crate::held_client::model::ReturnExpr;

    let super::CallTarget::RepoCallable { callee, .. } = target else {
        return false;
    };
    let file = project.file(callee.file);
    let Some(returns) = file.callable_returns.get(&callee.callable_id) else {
        return false;
    };
    !file.generator_callables.contains(&callee.callable_id)
        && !returns.is_empty()
        && returns.iter().all(
            |ret| matches!(ret, ReturnExpr::Expr(expr) if super::is_global_bun_redis(file, expr)),
        )
}
