//! Rollback decision for embedded EXPLAIN ANALYZE calls.
use crate::held_client::options::CompiledTransactionFactory;
use no_mistakes_postgres_engine::explain_write_rollback::embedded::{
    EmbeddedExplainRollback, RollbackStatus,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum RollbackDecision {
    RolledBack,
    Committed,
    UnrolledBackInTx,
    Autocommit,
}

pub(super) fn rollback_decision(
    ctx: Option<&EmbeddedExplainRollback>,
    helper_matches: &dyn Fn((u32, u32), usize) -> bool,
    factory: Option<&CompiledTransactionFactory>,
) -> RollbackDecision {
    let Some(ctx) = ctx else {
        return RollbackDecision::Autocommit;
    };
    for helper in &ctx.enclosing_helpers {
        if helper.executor_matches_callback
            && helper_matches(helper.call_span, helper.callback_argument)
        {
            return if helper.callback_status == RollbackStatus::Committed {
                RollbackDecision::Committed
            } else {
                RollbackDecision::RolledBack
            };
        }
    }
    let decision = transaction_decision(ctx);
    match factory.and_then(|factory| factory_decision(ctx, factory)) {
        // A factory's handle only ever adds proof to what the code itself shows.
        Some(handle) if decision != RollbackDecision::RolledBack => handle,
        _ => decision,
    }
}

/// The verdict for a write on a configured factory's handle, or `None` when SQL
/// ran through a property that is not the handle's configured client.
fn factory_decision(
    ctx: &EmbeddedExplainRollback,
    factory: &CompiledTransactionFactory,
) -> Option<RollbackDecision> {
    let handle = ctx.factory_handle.as_ref()?;
    if handle
        .client_properties
        .iter()
        .any(|property| Some(property) != factory.client_property.as_ref())
    {
        return None;
    }
    let status = if factory.rollback_on_dispose {
        handle.on_dispose
    } else {
        handle.explicit
    };
    Some(match status {
        RollbackStatus::RolledBack => RollbackDecision::RolledBack,
        RollbackStatus::Committed => RollbackDecision::Committed,
        RollbackStatus::Pending => RollbackDecision::UnrolledBackInTx,
    })
}

fn transaction_decision(ctx: &EmbeddedExplainRollback) -> RollbackDecision {
    if ctx.in_transaction {
        match ctx.post_status {
            RollbackStatus::RolledBack => RollbackDecision::RolledBack,
            RollbackStatus::Committed => RollbackDecision::Committed,
            RollbackStatus::Pending => RollbackDecision::UnrolledBackInTx,
        }
    } else if ctx.post_status == RollbackStatus::Committed {
        RollbackDecision::Committed
    } else {
        RollbackDecision::Autocommit
    }
}
