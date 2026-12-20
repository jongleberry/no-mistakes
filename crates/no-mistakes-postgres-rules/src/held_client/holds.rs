use super::helpers::HelperResolver;
use super::model::{ArgExpr, CallSite, FileId, PoolId, ProjectProjection};
use super::pools::{ExprResolution, PoolResolver};
use rustc_hash::{FxHashMap, FxHashSet};

/// A checkout alias: its name, declaring scope, and whether a nested block hides it.
/// Hidden aliases are released only by a closed-over helper, never directly.
pub(super) type Alias = (String, Option<usize>, bool);

pub(super) struct ResolvedCheckout {
    pub(super) connect_offset: u32,
    pub(super) owner: Option<u32>,
    pub(super) client_names: Vec<String>,
    pub(super) client_scopes: Vec<Option<usize>>,
    pub(super) hidden_names: Vec<String>,
    pub(super) hidden_scopes: Vec<Option<usize>>,
    pub(super) hold_start: u32,
    pub(super) hold_end: u32,
    pub(super) pool_id: PoolId,
}

pub(super) fn active_held_pools(
    site: &CallSite,
    held_callbacks: &FxHashMap<u32, FxHashSet<PoolId>>,
    held_checkouts: &[ResolvedCheckout],
) -> Vec<PoolId> {
    let mut pools: Vec<PoolId> = site
        .caller_id
        .and_then(|id| held_callbacks.get(&id))
        .into_iter()
        .flatten()
        .copied()
        .collect();
    for c in held_checkouts {
        if c.owner == site.caller_id && site.offset >= c.hold_start && site.offset < c.hold_end {
            pools.push(c.pool_id);
        }
    }
    pools
}

pub(super) fn active_client_names(
    site: &CallSite,
    held_checkouts: &[ResolvedCheckout],
    pool: Option<PoolId>,
) -> Vec<Vec<Alias>> {
    let mut names: Vec<Vec<Alias>> = Vec::new();
    for checkout in held_checkouts {
        if checkout.owner == site.caller_id
            && site.offset >= checkout.hold_start
            && site.offset < checkout.hold_end
            && pool.is_none_or(|pool| pool == checkout.pool_id)
        {
            let visible = checkout.client_names.iter().zip(
                checkout
                    .client_scopes
                    .iter()
                    .chain(std::iter::repeat(&None)),
            );
            let hidden = checkout.hidden_names.iter().zip(
                checkout
                    .hidden_scopes
                    .iter()
                    .chain(std::iter::repeat(&None)),
            );
            let scoped: Vec<Alias> = visible
                .map(|(name, scope)| (name.clone(), *scope, false))
                .chain(hidden.map(|(name, scope)| (name.clone(), *scope, true)))
                .collect();
            if !names.iter().any(|name| name == &scoped) {
                names.push(scoped);
            }
        }
    }
    names
}

pub(super) fn collect_held_checkouts(
    project: &ProjectProjection,
    pools: &PoolResolver<'_>,
    file_id: FileId,
) -> Vec<ResolvedCheckout> {
    let file = project.file(file_id);
    file.held_checkouts
        .iter()
        .filter_map(|checkout| {
            let site = file
                .call_sites
                .iter()
                .find(|s| s.offset == checkout.connect_offset && s.caller_id == checkout.owner)?;
            let ArgExpr::Member(receiver, prop) = &site.callee_expr else {
                return None;
            };
            if !pools.options.checkout(prop) {
                return None;
            }
            let ExprResolution::Pool(pool_id) =
                pools.resolve_expr(file_id, checkout.owner, receiver)
            else {
                return None;
            };
            Some(ResolvedCheckout {
                connect_offset: checkout.connect_offset,
                owner: checkout.owner,
                client_names: checkout.client_names.clone(),
                client_scopes: checkout.client_scopes.clone(),
                hidden_names: checkout.hidden_names.clone(),
                hidden_scopes: checkout.hidden_scopes.clone(),
                hold_start: checkout.hold_start,
                hold_end: checkout.hold_end,
                pool_id,
            })
        })
        .collect()
}

pub(super) fn collect_held_callbacks(
    project: &ProjectProjection,
    helpers: &HelperResolver,
    pools: &PoolResolver<'_>,
    file_id: FileId,
) -> FxHashMap<u32, FxHashSet<PoolId>> {
    let file = project.file(file_id);
    let mut held: FxHashMap<u32, FxHashSet<PoolId>> = FxHashMap::default();
    for site in &file.call_sites {
        let Some((pool_arg, ArgExpr::Callable(callback_id))) =
            transaction_arguments(project, helpers, pools, file_id, site)
        else {
            continue;
        };
        if file.generator_callables.contains(callback_id) {
            continue;
        }
        if let ExprResolution::Pool(pool_id) = pools.resolve_expr(file_id, site.caller_id, pool_arg)
        {
            held.entry(*callback_id).or_default().insert(pool_id);
        }
    }
    held
}

fn transaction_arguments<'a>(
    project: &ProjectProjection,
    helpers: &HelperResolver,
    pools: &PoolResolver<'_>,
    file_id: FileId,
    site: &'a CallSite,
) -> Option<(&'a ArgExpr, &'a ArgExpr)> {
    if let ArgExpr::Member(receiver, method) = &site.callee_expr {
        if pools.options.transaction_methods.contains(method) && site.spread_at.is_none() {
            return Some((receiver, site.arguments.last()?));
        }
    }
    let slots = helpers.resolve(project, file_id, site)?;
    if site
        .spread_at
        .is_some_and(|s| s <= slots.callback_argument || s <= slots.pool_argument)
    {
        return None;
    }
    Some((
        site.arguments.get(slots.pool_argument)?,
        site.arguments.get(slots.callback_argument)?,
    ))
}
