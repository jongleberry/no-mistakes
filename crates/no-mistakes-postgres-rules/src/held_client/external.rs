use super::model::{
    ArgExpr, CallSite, CallTarget, CallableKey, FileId, FileProjection, ImportKind,
    ProjectProjection,
};
use super::options::{CompiledOptions, ExemptExternal};
use rustc_hash::FxHashSet;

#[derive(Clone, Copy)]
pub(super) enum ExternalMatcher<'a> {
    Configured(&'a CompiledOptions),
    Exempt(&'a ExemptExternal),
}

impl ExternalMatcher<'_> {
    pub(super) fn matches_package(self, specifier: &str, export_path: Option<&str>) -> bool {
        match self {
            Self::Configured(opts) => {
                opts.is_external_module(specifier)
                    || (opts.bun_redis_external
                        && specifier == "bun"
                        && export_path.is_some_and(is_bun_redis_export_path))
            }
            Self::Exempt(ExemptExternal::Module(module)) => specifier == module,
            Self::Exempt(ExemptExternal::BunRedis) => {
                specifier == "bun" && export_path.is_some_and(is_bun_redis_export_path)
            }
        }
    }

    pub(super) fn matches_bun_redis_global(self) -> bool {
        match self {
            Self::Configured(opts) => opts.is_bun_redis_external(),
            Self::Exempt(ExemptExternal::Module(module)) => module == "bun",
            Self::Exempt(ExemptExternal::BunRedis) => true,
        }
    }
}

pub(super) fn is_direct_external_call(
    project: &ProjectProjection,
    options: &CompiledOptions,
    file_id: FileId,
    site: &CallSite,
) -> bool {
    is_global_fetch(project.file(file_id), site)
        || is_matched_external_call(project, file_id, site, ExternalMatcher::Configured(options))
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
        .filter_map(move |(index, exempt)| {
            let exempt = exempt.as_ref()?;
            is_matched_external_call(project, file_id, site, ExternalMatcher::Exempt(exempt))
                .then_some(index)
        })
}

fn is_matched_external_call(
    project: &ProjectProjection,
    file_id: FileId,
    site: &CallSite,
    matcher: ExternalMatcher<'_>,
) -> bool {
    matches!(&site.target, CallTarget::PackageExport { specifier, export_path } if matcher.matches_package(specifier, Some(export_path)))
        || matches!(&site.callee_expr, ArgExpr::Member(receiver, _) if expr_is_external_receiver(project, matcher, file_id, receiver, &mut FxHashSet::default(), &mut FxHashSet::default()))
}

mod bindings;
mod globals;
use bindings::{binding_construct_is_external, export_is_external, module_binding_is_external};
use globals::{is_bun_redis_export_path, is_global_bun, is_global_bun_redis, is_global_fetch};

fn call_is_external_package(
    project: &ProjectProjection,
    file_id: FileId,
    matcher: ExternalMatcher<'_>,
    offset: u32,
    active_callables: &mut FxHashSet<CallableKey>,
) -> bool {
    let file = project.file(file_id);
    file.call_sites
        .iter()
        .find(|s| s.offset == offset)
        .is_some_and(|s| {
            matches!(&s.target, CallTarget::PackageExport { specifier, export_path } if matcher.matches_package(specifier, Some(export_path)))
                || (matcher.matches_bun_redis_global()
                    && (bindings::returns_bun_redis(project, &s.target, active_callables)
                        || matches!(&s.callee_expr, ArgExpr::Member(recv, _) if is_global_bun_redis(file, recv))))
        })
}

fn member_is_external_receiver(
    project: &ProjectProjection,
    matcher: ExternalMatcher<'_>,
    file_id: FileId,
    inner: &ArgExpr,
    prop: &str,
    visited: &mut FxHashSet<(FileId, usize, String)>,
    active_callables: &mut FxHashSet<CallableKey>,
) -> bool {
    let file = project.file(file_id);
    if matcher.matches_bun_redis_global() && prop == "redis" && is_global_bun(file, inner) {
        return true;
    }
    if let ArgExpr::Local { scope: 0, name } = inner {
        if let Some(imp) = file.imports.get(name.as_str()) {
            if imp.target_file.is_none()
                && matches!(imp.kind, ImportKind::Namespace | ImportKind::Default)
                && matcher.matches_package(&imp.specifier, Some(prop))
            {
                return true;
            }
            if imp.kind == ImportKind::Namespace {
                if let Some(target) = imp.target_file {
                    return export_is_external(
                        project,
                        matcher,
                        target,
                        prop,
                        &mut FxHashSet::default(),
                        active_callables,
                    );
                }
            }
        }
    }
    expr_is_external_receiver(project, matcher, file_id, inner, visited, active_callables)
}

fn expr_is_external_receiver(
    project: &ProjectProjection,
    matcher: ExternalMatcher<'_>,
    file_id: FileId,
    expr: &ArgExpr,
    visited: &mut FxHashSet<(FileId, usize, String)>,
    active_callables: &mut FxHashSet<CallableKey>,
) -> bool {
    match expr {
        ArgExpr::Member(inner, prop) => member_is_external_receiver(
            project,
            matcher,
            file_id,
            inner,
            prop,
            visited,
            active_callables,
        ),
        ArgExpr::Local { scope, name } => {
            if !visited.insert((file_id, *scope, name.clone())) {
                return false;
            }
            let file = project.file(file_id);
            if binding_construct_is_external(file, matcher, *scope, name)
                || (*scope == 0
                    && module_binding_is_external(
                        project,
                        matcher,
                        file_id,
                        name,
                        &mut FxHashSet::default(),
                        active_callables,
                    ))
            {
                return true;
            }
            file.local_aliases
                .iter()
                .find(|a| a.scope == *scope && a.name == *name)
                .is_some_and(|a| {
                    expr_is_external_receiver(
                        project,
                        matcher,
                        file_id,
                        &a.target,
                        visited,
                        active_callables,
                    )
                })
        }
        ArgExpr::Call(offset) => {
            call_is_external_package(project, file_id, matcher, *offset, active_callables)
        }
        ArgExpr::Array
        | ArgExpr::Object(_)
        | ArgExpr::Callable(_)
        | ArgExpr::Field { .. }
        | ArgExpr::Undefined
        | ArgExpr::Unknown => false,
    }
}
