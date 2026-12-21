use super::{
    call_is_external_package, member_is_external_receiver, ArgExpr, CallableKey, ExemptExternal,
    ExternalMatcher, FileId, FileProjection, FxHashSet, ImportKind, ProjectProjection,
};

pub(super) fn binding_construct_is_external(
    file: &FileProjection,
    matcher: ExternalMatcher<'_>,
    scope: usize,
    name: &str,
) -> bool {
    file.binding_constructs.iter().any(|bc| {
        bc.scope == scope
            && bc.name == name
            && matcher.matches_package(&bc.construct.specifier, Some(&bc.construct.export_path))
    })
}

pub(super) fn module_binding_is_external(
    project: &ProjectProjection,
    matcher: ExternalMatcher<'_>,
    file_id: FileId,
    name: &str,
    visited: &mut FxHashSet<(FileId, String)>,
    active_callables: &mut FxHashSet<CallableKey>,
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
                return export_is_external(
                    project,
                    matcher,
                    target,
                    &imp.imported,
                    visited,
                    active_callables,
                );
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
            module_binding_is_external(project, matcher, file_id, t, visited, active_callables)
        }
        ArgExpr::Member(inner, prop) => member_is_external_receiver(
            project,
            matcher,
            file_id,
            inner,
            prop,
            &mut FxHashSet::default(),
            active_callables,
        ),
        ArgExpr::Call(offset) => {
            call_is_external_package(project, file_id, matcher, *offset, active_callables)
        }
        _ => false,
    }
}

pub(super) fn export_is_external(
    project: &ProjectProjection,
    matcher: ExternalMatcher<'_>,
    file_id: FileId,
    export_name: &str,
    visited: &mut FxHashSet<(FileId, String)>,
    active_callables: &mut FxHashSet<CallableKey>,
) -> bool {
    if !visited.insert((file_id, format!("export:{export_name}"))) {
        return false;
    }
    let file = project.file(file_id);
    if let Some(export) = file.exports.iter().find(|e| e.exported == export_name) {
        if let Some(reexport_file) = export.reexport_file {
            return export_is_external(
                project,
                matcher,
                reexport_file,
                &export.local,
                visited,
                active_callables,
            );
        }
        if let Some(spec) = export.reexport_specifier.as_deref() {
            return matcher.matches_package(spec, Some(export.local.as_str()));
        }
        return module_binding_is_external(
            project,
            matcher,
            file_id,
            &export.local,
            visited,
            active_callables,
        );
    }
    export_name != "default"
        && file.star_reexports.iter().any(|&star| {
            export_is_external(
                project,
                matcher,
                star,
                export_name,
                &mut visited.clone(),
                active_callables,
            )
        })
}

pub(super) fn returns_bun_redis(
    project: &ProjectProjection,
    target: &super::CallTarget,
    active_callables: &mut FxHashSet<CallableKey>,
) -> bool {
    use crate::held_client::model::ReturnExpr;

    let super::CallTarget::RepoCallable { callee, .. } = target else {
        return false;
    };
    let file = project.file(callee.file);
    let Some(returns) = file.callable_returns.get(&callee.callable_id) else {
        return false;
    };
    if file.generator_callables.contains(&callee.callable_id)
        || returns.is_empty()
        || !active_callables.insert(*callee)
    {
        return false;
    }
    let matcher = ExternalMatcher::Exempt(&ExemptExternal::BunRedis);
    let result = returns.iter().all(|ret| match ret {
        ReturnExpr::Expr(expr) => super::expr_is_external_receiver(
            project,
            matcher,
            callee.file,
            expr,
            &mut FxHashSet::default(),
            active_callables,
        ),
        ReturnExpr::Construct(site) => site.target_file.map_or_else(
            || matcher.matches_package(&site.specifier, Some(&site.export_path)),
            |target_file| {
                export_is_external(
                    project,
                    matcher,
                    target_file,
                    &site.export_path,
                    &mut FxHashSet::default(),
                    active_callables,
                )
            },
        ),
    });
    active_callables.remove(callee);
    result
}
