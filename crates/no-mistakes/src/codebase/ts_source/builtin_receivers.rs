pub(crate) use no_mistakes_ts_facts::builtin_receivers::*;

/// Only call graphs that ask for receiver proofs pay for them.
pub(crate) fn collect_for_plan(
    plan: super::facts::TsFactPlan,
    program: &oxc_ast::ast::Program<'_>,
) -> ProvenCalls {
    if plan.function_calls && (plan.call_eligibility || plan.builtin_receivers) {
        collect(program)
    } else {
        Default::default()
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "builtin_receivers_tests.rs"]
mod tests;
