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
                    return false;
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
                let before = summaries.before_release(callee, &guard.after_release);
                match pool {
                    Some(id) => !before.queried_pools.contains(&id),
                    None => !before.has_external_call,
                }
            })
        })
}

// Only synchronous collection methods execute the inline argument here.
// Registering a timer, for example, does not run its callback on this stack.
pub(super) fn synchronous_callback(site: &CallSite) -> Option<u32> {
    const METHODS: &[&str] = &[
        "map",
        "flatMap",
        "forEach",
        "filter",
        "find",
        "findIndex",
        "findLast",
        "findLastIndex",
        "some",
        "every",
        "reduce",
        "reduceRight",
        "sort",
        "toSorted",
    ];
    match (&site.callee_expr, site.arguments.first()) {
        (ArgExpr::Member(_, method), Some(ArgExpr::Callable(id)))
            if METHODS.contains(&method.as_str()) =>
        {
            Some(*id)
        }
        _ => None,
    }
}
