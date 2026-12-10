use super::external::is_direct_external_call;
use super::model::{ArgExpr, CallSite, FileId, FileProjection, PoolId, ProjectProjection};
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
    callee_id: u32,
    names: &[String],
    external: bool,
) -> bool {
    if names.is_empty() {
        return false;
    }
    names.iter().all(|name| {
        file.closure_guards.iter().any(|guard| {
            guard.owner == callee_id
                && guard.name == *name
                && if external {
                    guard.releases_before_external
                } else {
                    guard.releases_before_pool
                }
        })
    })
}
