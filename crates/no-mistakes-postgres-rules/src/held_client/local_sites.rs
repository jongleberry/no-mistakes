use super::external::is_direct_external_call;
use super::model::{
    ArgExpr, CallSite, CallableKey, FileId, FileProjection, PoolId, ProjectProjection,
};
use super::options::CompiledOptions;
use super::pools::{ExprResolution, PoolResolver};
use super::{TARGET_EXTERNAL_CALL, TARGET_HELD_POOL_QUERY};

pub(super) const MSG_DIRECT_POOL: &str = "This call uses the pool while a client from that pool is still checked out. Use the checked-out client, or release it first.";
pub(super) const MSG_DIRECT_EXTERNAL: &str = "This awaited call runs while a pooled client is checked out. Move it outside the transaction or release the client first.";
pub(super) const MSG_SAME_FILE_POOL: &str = "This helper queries or connects on the held pool while a client from that pool is checked out. Pass the transaction client into the helper, or run it after the transaction finishes.";
pub(super) const MSG_SAME_FILE_EXTERNAL: &str = "This helper performs an external call while a pooled client is checked out. Move the external call outside the transaction or release the client first.";

pub(super) fn direct_hit<'a>(
    project: &ProjectProjection,
    options: &CompiledOptions,
    pools: &PoolResolver<'a>,
    file_id: FileId,
    site: &CallSite,
    held_pools: &[PoolId],
) -> Option<(&'static str, &'static str)> {
    if direct_pool(pools, file_id, site, held_pools) {
        return Some((TARGET_HELD_POOL_QUERY, MSG_DIRECT_POOL));
    }
    if site.awaited && is_direct_external_call(project, options, file_id, site) {
        return Some((TARGET_EXTERNAL_CALL, MSG_DIRECT_EXTERNAL));
    }
    None
}

fn direct_pool(
    pools: &PoolResolver<'_>,
    file_id: FileId,
    site: &CallSite,
    held_pools: &[PoolId],
) -> bool {
    let ArgExpr::Member(receiver, prop) = &site.callee_expr else {
        return false;
    };
    if prop != "query" && prop != "connect" {
        return false;
    }
    let ExprResolution::Pool(pool_id) = pools.resolve_expr(file_id, site.caller_id, receiver)
    else {
        return false;
    };
    held_pools.contains(&pool_id)
}

pub(super) fn guard_suppresses(
    file: &FileProjection,
    site: &CallSite,
    callee: CallableKey,
    names: &[Vec<String>],
    summaries: &mut super::summaries::SummaryIndex<'_>,
    pool: Option<PoolId>,
) -> bool {
    !names.is_empty()
        && names.iter().all(|aliases| {
            file.closure_guards.iter().any(|guard| {
                if guard.owner != callee.callable_id {
                    return guard.parameter.is_none()
                        && aliases.contains(&guard.name)
                        && summaries.continuation_releases(callee, guard, pool);
                }
                let released = match guard.parameter {
                    Some(index) => {
                        if index < site.bound_count
                            || site.spread_at.is_some_and(|spread| spread <= index)
                        {
                            return false;
                        }
                        let arg =
                            guard
                                .properties
                                .iter()
                                .fold(site.arguments.get(index), |arg, key| match arg {
                                    Some(ArgExpr::Object(fields)) => fields.get(key),
                                    _ => None,
                                });
                        let Some(ArgExpr::Local { name, .. }) = arg else {
                            return false;
                        };
                        name
                    }
                    None => &guard.name,
                };
                if !aliases.contains(released) {
                    return false;
                }
                let before = summaries.before_release(callee, guard);
                match pool {
                    Some(id) => !before.queried_pools.contains(&id),
                    None => !before.has_external_call,
                }
            })
        })
}

pub(super) fn argument<'a>(
    pools: &PoolResolver<'a>,
    file: FileId,
    arg: &'a ArgExpr,
) -> &'a ArgExpr {
    if let ArgExpr::Local { scope, name } = arg {
        return pools
            .aliases
            .get(&(file, *scope, name.as_str()))
            .copied()
            .unwrap_or(arg);
    }
    arg
}

pub(super) fn joins_result(file: &FileProjection, site: &CallSite) -> bool {
    site.awaited || site.caller_id
        .and_then(|id| file.callable_returns.get(&id))
        .is_some_and(|returns| returns.iter().any(|value| matches!(value, super::model::ReturnExpr::Expr(ArgExpr::Call(offset)) if *offset == site.offset)))
}

/// A callback runs either to its first suspension or through a promise join.
pub(super) fn callback_run(
    pools: &PoolResolver<'_>,
    file: FileId,
    site: &CallSite,
    joined: bool,
) -> Option<(CallableKey, bool)> {
    let ArgExpr::Member(receiver, method) = &site.callee_expr else {
        return None;
    };
    let receiver = argument(pools, file, receiver);
    let (callback, joined) = match (receiver, method.as_str()) {
        (ArgExpr::Local { scope: 0, name }, "from") if name == "Array" => {
            (site.arguments.get(1), false)
        }
        (ArgExpr::Local { scope: 0, name }, "all" | "allSettled" | "race" | "any")
            if joined && name == "Promise" =>
        {
            let ArgExpr::Call(offset) = argument(pools, file, site.arguments.first()?) else {
                return None;
            };
            let mapper = pools.calls_by_offset.get(&(file, *offset))?;
            let callback = match &mapper.callee_expr {
                ArgExpr::Member(_, method) if method == "map" => mapper.arguments.first(),
                ArgExpr::Member(receiver, method)
                    if method == "from"
                        && matches!(receiver.as_ref(), ArgExpr::Local { scope: 0, name } if name == "Array") =>
                {
                    mapper.arguments.get(1)
                }
                _ => None,
            };
            (callback, matches!(method.as_str(), "all" | "allSettled"))
        }
        (_, "then" | "catch" | "finally") if joined => (site.arguments.first(), true),
        (
            ArgExpr::Array,
            "map" | "flatMap" | "forEach" | "filter" | "find" | "findIndex" | "findLast"
            | "findLastIndex" | "some" | "every" | "reduce" | "reduceRight" | "sort" | "toSorted",
        ) => (site.arguments.first(), false),
        _ => return None,
    };
    let target = match argument(pools, file, callback?) {
        ArgExpr::Callable(id) => CallableKey {
            file,
            callable_id: *id,
        },
        ArgExpr::Local { scope: 0, name } => {
            use super::helpers::{resolve_module_callable, ResolvedExportTarget};
            let ResolvedExportTarget::Callable(target) =
                resolve_module_callable(pools.project, file, name, &mut Default::default())?
            else {
                return None;
            };
            target
        }
        ArgExpr::Local { scope, name } => CallableKey {
            file,
            callable_id: *pools
                .project
                .file(file)
                .scoped_callables
                .get(scope)?
                .get(name.as_str())?,
        },
        _ => return None,
    };
    // A declaration no longer proves the callback identity after a write.
    // Calling a generator only creates an iterator, even before its first await.
    let owner = pools.project.file(target.file);
    if owner.reassigned.contains(&target.callable_id)
        || owner.generator_callables.contains(&target.callable_id)
    {
        return None;
    }
    Some((target, joined))
}
