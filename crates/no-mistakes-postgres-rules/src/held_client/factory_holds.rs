use super::helpers::HelperResolver;
use super::holds::ResolvedCheckout;
use super::model::{
    ArgExpr, CallSite, CallTarget, CallableKey, FileId, HeldCheckout, PoolId, ProjectProjection,
};
use super::pool_use::Reach;
use super::pools::PoolResolver;
use super::summaries::SummaryIndex;

pub(super) fn resolve_factory_checkout(
    project: &ProjectProjection,
    helpers: &HelperResolver,
    pools: &PoolResolver<'_>,
    summaries: &mut SummaryIndex<'_>,
    file_id: FileId,
    checkout: &HeldCheckout,
    end_methods: &[String],
) -> Option<ResolvedCheckout> {
    let file = project.file(file_id);
    let site = file
        .call_sites
        .iter()
        .find(|s| s.offset == checkout.connect_offset && s.caller_id == checkout.owner)?;
    let factory = helpers.resolve_factory(project, file_id, site)?;
    if factory.end_methods != end_methods {
        return None;
    }
    let held_pools = resolve_call_pools(pools, summaries, file_id, site, factory.pool_argument);
    Some(ResolvedCheckout {
        connect_offset: checkout.connect_offset,
        owner: checkout.owner,
        client_names: checkout.client_names.clone(),
        client_scopes: checkout.client_scopes.clone(),
        hidden_names: checkout.hidden_names.clone(),
        hidden_scopes: checkout.hidden_scopes.clone(),
        hold_start: checkout.hold_start,
        hold_end: checkout.hold_end,
        opaque_factory: if (held_pools.is_empty() || factory.pool.is_some())
            && factory.pool_argument.is_none()
        {
            FactoryCall::from_site(site)
        } else {
            None
        },
        pools: held_pools,
        is_factory: true,
    })
}

pub(super) fn resolve_call_pools(
    pools: &PoolResolver<'_>,
    summaries: &mut SummaryIndex<'_>,
    file_id: FileId,
    site: &CallSite,
    pool_argument: Option<usize>,
) -> Vec<PoolId> {
    let mut out = Vec::new();
    if let Some(pool_idx) = pool_argument {
        if site.spread_at.is_none_or(|s| pool_idx < s) {
            if let Some(arg) = site.arguments.get(pool_idx) {
                if let Some(id) = pools.held_pool(file_id, site.caller_id, arg) {
                    out.push(id);
                }
            }
        }
        return out;
    }
    if let CallTarget::RepoCallable { callee, .. } = &site.target {
        let summary = summaries.summarize(*callee, true);
        let reach = Reach::call(file_id, *callee, site);
        let reached = |&used| Some(pools.reached(reach, used)?.pool);
        out.extend(summary.queried_pools.iter().filter_map(reached));
        for &param_idx in &summary.queried_params {
            if site.spread_at.is_some_and(|s| s <= param_idx) {
                continue;
            }
            if let Some(arg) = site.arguments.get(param_idx) {
                if let Some(id) = pools.held_pool(file_id, site.caller_id, arg) {
                    out.push(id);
                }
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

pub(super) fn is_factory_client_call(site: &CallSite, checkouts: &[ResolvedCheckout]) -> bool {
    let (scope, name) = match &site.callee_expr {
        ArgExpr::Local { scope, name } => (*scope, name.as_str()),
        ArgExpr::Member(inner, _) => match inner.as_ref() {
            ArgExpr::Local { scope, name } => (*scope, name.as_str()),
            _ => return false,
        },
        _ => return false,
    };
    checkouts.iter().any(|c| {
        c.is_factory
            && c.owner == site.caller_id
            && site.offset >= c.hold_start
            && site.offset < c.hold_end
            && c.client_names
                .iter()
                .zip(c.client_scopes.iter().chain(std::iter::repeat(&None)))
                .any(|(client, client_scope)| {
                    client == name && client_scope.is_none_or(|s| s == scope)
                })
    })
}

/// A configured declaration is evidence for its default pool only. An
/// options argument can redirect a checkout even when its shape is unknown.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) struct FactoryCall {
    pub(super) declaration: CallableKey,
    pub(super) has_arguments: bool,
}

impl FactoryCall {
    pub(super) fn from_site(site: &CallSite) -> Option<Self> {
        // An unknown prefix already has a diagnostic at the factory call.
        if site.spread_at == Some(0) {
            return None;
        }
        let CallTarget::RepoCallable { callee, .. } = site.target else {
            return None;
        };
        Some(Self {
            declaration: callee,
            has_arguments: !site.arguments.is_empty() || site.spread_at.is_some(),
        })
    }
}
