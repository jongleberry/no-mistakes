use super::factory_holds::{resolve_call_pools, resolve_factory_checkout};
use super::helpers::HelperResolver;
use super::model::{ArgExpr, CallSite, FileId, PoolId, ProjectProjection};
use super::pools::PoolResolver;
use super::summaries::SummaryIndex;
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
    pub(super) pools: Vec<PoolId>,
    pub(super) opaque_factory: Option<super::factory_holds::FactoryCall>,
    pub(super) is_factory: bool,
}

#[derive(Default)]
pub(super) struct HeldCallback {
    pub(super) pools: FxHashSet<PoolId>,
}

pub(super) fn active_holds(
    site: &CallSite,
    held_callbacks: &FxHashMap<u32, HeldCallback>,
    held_checkouts: &[ResolvedCheckout],
) -> (bool, Vec<PoolId>) {
    let mut active = false;
    let mut pools = Vec::new();
    if let Some(cb) = site.caller_id.and_then(|id| held_callbacks.get(&id)) {
        active = true;
        pools.extend(cb.pools.iter().copied());
    }
    for c in held_checkouts {
        if c.owner == site.caller_id && site.offset >= c.hold_start && site.offset < c.hold_end {
            active = true;
            pools.extend(c.pools.iter().copied());
        }
    }
    (active, pools)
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
            && pool.is_none_or(|pool| checkout.pools.contains(&pool))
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
    helpers: &HelperResolver,
    pools: &PoolResolver<'_>,
    summaries: &mut SummaryIndex<'_>,
    file_id: FileId,
) -> Vec<ResolvedCheckout> {
    let file = project.file(file_id);
    file.held_checkouts
        .iter()
        .filter_map(|checkout| {
            if let Some(end_methods) = checkout.factory_end_methods.as_deref() {
                return resolve_factory_checkout(
                    project,
                    helpers,
                    pools,
                    summaries,
                    file_id,
                    checkout,
                    end_methods,
                );
            }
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
            let held = pools.held_pools(file_id, checkout.owner, receiver)?;
            Some(ResolvedCheckout {
                connect_offset: checkout.connect_offset,
                owner: checkout.owner,
                client_names: checkout.client_names.clone(),
                client_scopes: checkout.client_scopes.clone(),
                hidden_names: checkout.hidden_names.clone(),
                hidden_scopes: checkout.hidden_scopes.clone(),
                hold_start: checkout.hold_start,
                hold_end: checkout.hold_end,
                pools: held,
                opaque_factory: None,
                is_factory: false,
            })
        })
        .collect()
}

pub(super) fn collect_held_callbacks(
    project: &ProjectProjection,
    helpers: &HelperResolver,
    pools: &PoolResolver<'_>,
    summaries: &mut SummaryIndex<'_>,
    file_id: FileId,
) -> FxHashMap<u32, HeldCallback> {
    let file = project.file(file_id);
    let mut held: FxHashMap<u32, HeldCallback> = FxHashMap::default();
    for site in &file.call_sites {
        let Some((pool_arg, ArgExpr::Callable(callback_id), configured)) =
            transaction_arguments(project, helpers, pools, file_id, site)
        else {
            continue;
        };
        if file.generator_callables.contains(callback_id) {
            continue;
        }
        match pool_arg {
            Some(pool_arg) => {
                // A configured helper holds its callback even when its pool is not known.
                let found = pools.held_pools(file_id, site.caller_id, pool_arg);
                if configured || found.is_some() {
                    let entry = held.entry(*callback_id).or_default();
                    entry.pools.extend(found.unwrap_or_default());
                }
            }
            None => {
                let entry = held.entry(*callback_id).or_default();
                entry
                    .pools
                    .extend(resolve_call_pools(pools, summaries, file_id, site, None));
            }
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
) -> Option<(Option<&'a ArgExpr>, &'a ArgExpr, bool)> {
    if let ArgExpr::Member(receiver, method) = &site.callee_expr {
        if pools.options.transaction_methods.contains(method) && site.spread_at.is_none() {
            return Some((Some(receiver), site.arguments.last()?, false));
        }
    }
    let slots = helpers.resolve(project, file_id, site)?;
    if site.spread_at.is_some_and(|s| {
        s <= slots.callback_argument || slots.pool_argument.is_some_and(|p| s <= p)
    }) {
        return None;
    }
    let pool = match slots.pool_argument {
        Some(idx) => Some(site.arguments.get(idx)?),
        None => None,
    };
    Some((pool, site.arguments.get(slots.callback_argument)?, true))
}
