use super::{builtins, classify_builtin_site, reexports, site_key, FileEnv, ResolvedApi};
use crate::codebase::dependencies::extract::{
    CallableId, InvocationKind, ValueCall, ValueExpression,
};
use crate::codebase::dependencies::graph::{
    KnownCallTargetRef, NodeId, ResolvedCallSite, ResolvedCallTarget,
};
use crate::fx::{FxHashMap, FxHashSet};
use std::path::Path;

pub(super) fn local_targets<'a>(
    file: &'a Path,
    site: &'a ResolvedCallSite,
) -> impl Iterator<Item = CallableId> + 'a {
    std::iter::once(site)
        .chain(&site.alternatives)
        .flat_map(ResolvedCallSite::target_nodes)
        .filter_map(move |node| local_node(file, node))
}

fn local_node(file: &Path, node: &NodeId) -> Option<CallableId> {
    match node {
        NodeId::Symbol {
            file: target_file,
            callable_id,
            ..
        } if target_file.as_ref() == file => *callable_id,
        _ => None,
    }
}

pub(in super::super) fn calls_publisher(
    env: &FileEnv<'_>,
    site: &ResolvedCallSite,
    sites_by_caller: &FxHashMap<CallableId, Vec<&ResolvedCallSite>>,
    calls_by_key: &FxHashMap<super::CallKey<'_>, Vec<&ValueCall>>,
    memo: &mut FxHashMap<CallableId, bool>,
) -> bool {
    site.invocation == InvocationKind::Call
        && local_targets(env.file, site).any(|target| {
            *memo
                .entry(target)
                .or_insert_with(|| reaches_publisher(env, target, sites_by_caller, calls_by_key))
        })
}

fn reaches_publisher(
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
        pending.extend(candidate.node.and_then(|node| local_node(env.file, node)));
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
                let Some(argument) = call.arguments.get(slot) else {
                    continue;
                };
                match reexports::resolve_imported_expr(env, argument) {
                    Some(ResolvedApi::Target(..)) => return true,
                    Some(ResolvedApi::Unanalyzable)
                        if unresolved_import_reaches_publisher(env, argument) =>
                    {
                        return true;
                    }
                    _ => {}
                }
                match argument {
                    ValueExpression::Callable(callback) => pending.push(*callback),
                    ValueExpression::Named {
                        name,
                        scope: Some(scope),
                        ..
                    } => {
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

#[cfg(test)]
#[path = "scoped_helpers_tests.rs"]
mod tests;
