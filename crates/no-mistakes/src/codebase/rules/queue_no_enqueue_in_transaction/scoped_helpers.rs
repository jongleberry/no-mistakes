use super::{FileEnv, ResolvedApi, builtins, classify_builtin_site, reexports, site_key};
use crate::codebase::dependencies::extract::{CallableId, ValueCall, ValueExpression};
use crate::codebase::dependencies::graph::{
    KnownCallTargetRef, NodeId, ResolvedCallSite, ResolvedCallTarget,
};
use crate::fx::{FxHashMap, FxHashSet};

pub(super) fn local_target(env: &FileEnv<'_>, site: &ResolvedCallSite) -> Option<CallableId> {
    if !site.alternatives.is_empty()
        || !matches!(site.target, ResolvedCallTarget::RepositoryFunction { .. })
    {
        return None;
    }
    local_node(env, site.target_node.as_ref())
}

fn local_node(env: &FileEnv<'_>, node: Option<&NodeId>) -> Option<CallableId> {
    match node {
        Some(NodeId::Symbol {
            file, callable_id, ..
        }) if file.as_ref() == env.file => *callable_id,
        _ => None,
    }
}

pub(super) fn reaches_publisher(
    env: &FileEnv<'_>,
    root: CallableId,
    sites_by_caller: &FxHashMap<CallableId, Vec<&ResolvedCallSite>>,
    calls_by_key: &FxHashMap<super::CallKey<'_>, Vec<&ValueCall>>,
) -> bool {
    let mut pending = vec![root];
    let mut visited = FxHashSet::default();
    while let Some(owner) = pending.pop() {
        if !visited.insert(owner)
            || env
                .file_facts
                .value_flow
                .generator_callables
                .contains(&owner)
        {
            continue;
        }
        for site in sites_by_caller.get(&owner).into_iter().flatten() {
            let call = calls_by_key.get(&site_key(site)).and_then(|calls| {
                calls
                    .iter()
                    .copied()
                    .find(|call| call.context == Some(owner))
            });
            if call.is_some_and(|call| call.bound) {
                continue;
            }
            if inspect_site(env, site, call, owner, &mut pending) {
                return true;
            }
        }
    }
    false
}

fn inspect_site(
    env: &FileEnv<'_>,
    site: &ResolvedCallSite,
    call: Option<&ValueCall>,
    owner: CallableId,
    pending: &mut Vec<CallableId>,
) -> bool {
    for candidate in site.targets() {
        if let KnownCallTargetRef::ModuleExport {
            specifier,
            export_path,
            ..
        } = candidate.target
        {
            let publisher = match reexports::follow_export(
                env.ctx,
                env.file,
                specifier,
                export_path,
                &|m, e| env.ctx.targets.publishers.contains(&(m, e)),
            ) {
                ResolvedApi::Target(..) => true,
                ResolvedApi::Unanalyzable => reexports::reaches_module(
                    env.ctx,
                    env.file,
                    specifier,
                    Some(export_path),
                    &env.ctx.targets.publisher_modules,
                ),
                ResolvedApi::Other => false,
            };
            if publisher {
                return true;
            }
        }
        pending.extend(local_node(env, candidate.node));
    }
    if let Some(call) = call {
        if matches!(site.target, ResolvedCallTarget::Unknown)
            && unresolved_import_reaches_publisher(env, &call.callee)
        {
            return true;
        }
        let builtin = match &site.target {
            ResolvedCallTarget::Global { name } => builtins::global_target_callbacks(name),
            ResolvedCallTarget::Unknown => classify_builtin_site(env, site, call, owner, 0),
            _ => None,
        };
        if let Some(builtin) = builtin {
            for &slot in builtin.callbacks {
                if call.spread_at.is_some_and(|spread| spread <= slot) {
                    break;
                }
                match call.arguments.get(slot) {
                    Some(ValueExpression::Callable(callback)) => pending.push(*callback),
                    Some(ValueExpression::Named {
                        name,
                        scope: Some(scope),
                        ..
                    }) => {
                        pending.extend(env.local_callable(*scope, name));
                    }
                    _ => {}
                }
            }
        }
    }
    site.alternatives
        .iter()
        .any(|alt| inspect_site(env, alt, call, owner, pending))
}

fn unresolved_import_reaches_publisher(env: &FileEnv<'_>, expr: &ValueExpression) -> bool {
    let mut receiver = expr;
    while let ValueExpression::Member(inner, _) = receiver {
        receiver = inner;
    }
    let ValueExpression::Named {
        name,
        scope: None | Some(0),
        ..
    } = receiver
    else {
        return false;
    };
    env.imports.get(name.as_str()).is_some_and(|binding| {
        reexports::binding_reaches_module(
            env.ctx,
            env.file,
            binding,
            &env.ctx.targets.publisher_modules,
        )
    })
}
