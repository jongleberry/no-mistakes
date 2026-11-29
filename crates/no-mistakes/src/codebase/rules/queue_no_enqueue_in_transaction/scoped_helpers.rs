use super::{exact_target, reexports, site_key, FileEnv, ResolvedApi};
use crate::codebase::dependencies::extract::{CallableId, ValueCall};
use crate::codebase::dependencies::graph::{NodeId, ResolvedCallSite, ResolvedCallTarget};
use crate::fx::{FxHashMap, FxHashSet};

pub(super) fn local_target(env: &FileEnv<'_>, site: &ResolvedCallSite) -> Option<CallableId> {
    if !site.alternatives.is_empty()
        || !matches!(site.target, ResolvedCallTarget::RepositoryFunction { .. })
    {
        return None;
    }
    match &site.target_node {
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
        if !visited.insert(owner) {
            continue;
        }
        for site in sites_by_caller.get(&owner).into_iter().flatten() {
            if calls_by_key.get(&site_key(site)).is_some_and(|calls| {
                calls
                    .iter()
                    .any(|call| call.context == Some(owner) && call.bound)
            }) {
                continue;
            }
            if exact_target(site).is_some_and(|(module, export)| {
                matches!(
                    reexports::follow_export(env.ctx, env.file, module, export, &|m, e| {
                        env.ctx.targets.publishers.contains(&(m, e))
                    }),
                    ResolvedApi::Target(..)
                )
            }) {
                return true;
            }
            pending.extend(local_target(env, site));
        }
    }
    false
}
