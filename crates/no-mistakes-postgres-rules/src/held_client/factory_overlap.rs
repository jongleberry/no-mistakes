use super::factory_selection::{FactoryCall, Selection};
use super::helpers::HelperResolver;
use super::holds::ResolvedCheckout;
use super::model::{ArgExpr, CallSite, CallTarget, CallableKey, FileId};
use super::pools::PoolResolver;
use super::summaries::SummaryIndex;

const SECOND_CHECKOUT: &str = "This call opens a second transaction through the same factory while the first is held. Pass the existing transaction handle or finish the first transaction before this call.";
const SHARED_CHECKOUT: &str = "This call opens a second transaction on the same configured pool while the first is held. Pass the existing transaction handle or finish the first transaction before this call.";
const DEFAULT_COMPARISON: &str = "The explicit pool may be the configured default. Pass the same pool explicitly to both factories or finish the first transaction before this call.";
const UNKNOWN_POOL: &str = "Transaction factory arguments may select another pool. Pass the existing transaction handle or configure poolArgument for an explicit pool parameter.";

impl super::mappers::Holder<'_> {
    pub(super) fn factory_overlap(
        &self,
        pools: &PoolResolver<'_>,
        site: &CallSite,
        callee: CallableKey,
        summaries: &SummaryIndex<'_>,
        helpers: &HelperResolver,
    ) -> Option<(&'static str, &'static str)> {
        let held = self
            .checkouts
            .iter()
            .filter(|checkout| {
                checkout.owner == site.caller_id
                    && (checkout.hold_start..checkout.hold_end).contains(&site.offset)
            })
            .filter_map(|checkout| {
                let first = checkout.factory_call?;
                // A helper receiving this handle can join instead of taking its
                // fallback checkout. Arguments to the factory itself select a pool.
                if first.declaration != callee
                    && !helpers.shared_pool(first.declaration, callee)
                    && site
                        .arguments
                        .iter()
                        .any(|arg| receives_handle(pools, self.file, checkout, arg))
                {
                    return None;
                }
                Some(first)
            });
        let mut uncertain = None;
        for first in held {
            let calls = std::iter::once((self.file, site, None)).chain(
                summaries
                    .immediate_calls(callee)
                    .map(|inner| (callee.file, inner, Some((self.file, site)))),
            );
            for (file, call, caller) in calls {
                let Some(factory) = helpers.resolve_factory(pools.project, file, call) else {
                    // A second helper may bypass the checkout. Keep this advisory
                    // limited to named factories that forward a pool parameter.
                    if caller.is_some()
                        && forwards_again(pools, helpers, summaries, first.declaration, call)
                    {
                        uncertain = Some(("unanalyzable", UNKNOWN_POOL));
                    }
                    continue;
                };
                let Some(next) = FactoryCall::from_site(call, factory.pool_argument, |arg| {
                    Selection::argument(pools, file, call, arg, caller)
                }) else {
                    continue;
                };
                let message = if first.declaration == next.declaration {
                    SECOND_CHECKOUT
                } else if helpers.shared_pool(first.declaration, next.declaration) {
                    SHARED_CHECKOUT
                } else {
                    continue;
                };
                if first.selection == Selection::Unknown || next.selection == Selection::Unknown {
                    uncertain = Some(("unanalyzable", UNKNOWN_POOL));
                } else if first.selection == next.selection {
                    return Some((super::TARGET_HELD_POOL_QUERY, message));
                } else if first.selection == Selection::Default
                    || next.selection == Selection::Default
                {
                    uncertain = Some(("unanalyzable", DEFAULT_COMPARISON));
                }
            }
        }
        uncertain
    }
}

fn forwards_again(
    pools: &PoolResolver<'_>,
    helpers: &HelperResolver,
    summaries: &SummaryIndex<'_>,
    held: CallableKey,
    call: &CallSite,
) -> bool {
    let CallTarget::RepoCallable { callee, .. } = call.target else {
        return false;
    };
    summaries.immediate_calls(callee).any(|inner| {
        let CallTarget::RepoCallable {
            callee: factory, ..
        } = inner.target
        else {
            return false;
        };
        helpers.shared_pool(held, factory)
            && helpers
                .resolve_factory(pools.project, callee.file, inner)
                .and_then(|entry| entry.pool_argument)
                .and_then(|slot| inner.arguments.get(slot))
                .is_some_and(|arg| {
                    matches!(
                        pools.resolve_expr(callee.file, inner.caller_id, arg),
                        super::pools::ExprResolution::Param(_)
                    )
                })
    })
}

fn receives_handle(
    pools: &PoolResolver<'_>,
    file: FileId,
    checkout: &ResolvedCheckout,
    arg: &ArgExpr,
) -> bool {
    let handle = |value: &ArgExpr| {
        let ArgExpr::Local { scope, name } = value else {
            return false;
        };
        checkout.client_names.iter().enumerate().any(|(i, client)| {
            client == name
                && checkout
                    .client_scopes
                    .get(i)
                    .copied()
                    .flatten()
                    .is_none_or(|s| s == *scope)
        })
    };
    if handle(arg) {
        return true;
    }
    let object = match arg {
        ArgExpr::Local { scope, name } => {
            pools.aliases.get(&(file, *scope, name.as_str())).copied()
        }
        _ => Some(arg),
    };
    matches!(object, Some(ArgExpr::Object(fields)) if fields.values().any(handle))
}
