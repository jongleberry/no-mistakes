use super::callbacks::CallbackWalk;
use super::host::TransactionRuleHost;
use super::receivers::FileEnv;
use crate::call_graph::CallSiteView;
use no_mistakes_ts_facts::extract::CallableId;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct CallbackContext {
    pub(super) tx_owner: CallableId,
    pub(super) promise_executor: bool,
    pub(super) deferred: bool,
}

impl CallbackContext {
    pub(super) fn ordinary(tx_owner: CallableId) -> Self {
        Self {
            tx_owner,
            promise_executor: false,
            deferred: false,
        }
    }
}

impl CallbackWalk<'_> {
    pub(super) fn visited_in_transaction(&self, caller: CallableId, tx_owner: CallableId) -> bool {
        [false, true].into_iter().any(|promise_executor| {
            [false, true].into_iter().any(|deferred| {
                self.visited.contains(&(
                    caller,
                    CallbackContext {
                        tx_owner,
                        promise_executor,
                        deferred,
                    },
                ))
            })
        })
    }

    pub(super) fn site_is_deferred<H: TransactionRuleHost>(
        &self,
        env: &FileEnv<'_, H>,
        site: &H::Site,
        context: CallbackContext,
    ) -> bool {
        context.deferred
            || site.caller_id().is_some_and(|caller| {
                (context.promise_executor || (self.defer_async && caller != context.tx_owner))
                    && env
                        .file_facts
                        .value_flow
                        .scoped_handles
                        .first_await_ends
                        .get(&caller)
                        .is_some_and(|end| *end <= site.offset())
            })
    }

    pub(super) fn report_deferred<H: TransactionRuleHost>(
        &mut self,
        env: &FileEnv<'_, H>,
        site: &H::Site,
    ) {
        self.report_unanalyzable(env, site,
            "publish inside an async built-in callback may run after the transaction closes; move the publish after commit");
    }
}
