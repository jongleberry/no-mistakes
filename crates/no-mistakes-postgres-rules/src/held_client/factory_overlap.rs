use super::factory_holds::FactoryCall;
use super::helpers::HelperResolver;
use super::holds::ResolvedCheckout;
use super::model::{ArgExpr, CallSite, CallableKey, FileId};
use super::pools::PoolResolver;
use super::summaries::SummaryIndex;

const SECOND_CHECKOUT: &str = "This call opens a second transaction through the same factory while the first is held. Pass the existing transaction handle or finish the first transaction before this call.";
const SHARED_CHECKOUT: &str = "This call opens a second transaction on the same configured pool while the first is held. Pass the existing transaction handle or finish the first transaction before this call.";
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
                let first = checkout.opaque_factory?;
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
            for next in FactoryCall::from_site(site).into_iter().chain(
                summaries
                    .immediate_calls(callee)
                    .filter_map(FactoryCall::from_site),
            ) {
                let message = if first.declaration == next.declaration {
                    SECOND_CHECKOUT
                } else if helpers.shared_pool(first.declaration, next.declaration) {
                    SHARED_CHECKOUT
                } else {
                    continue;
                };
                if !first.has_arguments && !next.has_arguments {
                    return Some((super::TARGET_HELD_POOL_QUERY, message));
                }
                uncertain = Some(("unanalyzable", UNKNOWN_POOL));
            }
        }
        uncertain
    }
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
