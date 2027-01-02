use no_mistakes_postgres_engine::{EmbeddedSqlCall, EmbeddedSqlOptions};

pub(super) fn select(
    calls: &[EmbeddedSqlCall],
    profile: &EmbeddedSqlOptions,
) -> Vec<EmbeddedSqlCall> {
    calls
        .iter()
        .filter(|call| {
            profile.executor_names.contains(&call.callee)
                && call
                    .unproven_receiver_evidence
                    .as_ref()
                    .is_none_or(|evidence| {
                        evidence.retains_candidate(
                            &profile.executor_factory_names,
                            &profile.executor_type_names,
                        )
                    })
        })
        .cloned()
        .map(|mut call| {
            call.lock_scope_analysis = profile.track_transaction_helpers;
            call.track_share_lock_writes = profile.track_share_lock_writes;
            call.track_redundant_prelocks = profile.track_redundant_prelocks;
            call
        })
        .collect()
}
