pub use no_mistakes_ts_facts::extract::*;

use crate::codebase::ts_source::facts::TsFactPlan;
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::Program;

pub(crate) fn extract_import_facts_with_forwarders(
    program: &Program<'_>,
    source: &str,
    plan: TsFactPlan,
    injected_require: bool,
    forwarders: std::sync::Arc<FxHashSet<u32>>,
    mapper_bindings: FxHashMap<u32, u32>,
) -> ImportFacts {
    let demands = ExtractDemands {
        resources: plan.resources,
        injected_require,
        per_item_calls: plan.per_item_calls,
        query_chunk_proofs: plan.query_chunk_proofs,
        value_flow: plan.needs_value_flow(),
        identifier_provenance: plan.identifier_provenance,
        // Query chunk proofs also collect per-item calls. Both paths need dead
        // ranges and parameter spans when tracing callbacks through value flow.
        call_eligibility: plan.call_eligibility
            || ((plan.per_item_calls || plan.query_chunk_proofs) && plan.value_flow),
        scoped_transaction_handles: plan.scoped_transaction_handles,
        held_client_facts: plan.held_client_facts,
    };
    extract_import_facts_with_prepared_mapper_bindings(
        program,
        source,
        demands,
        forwarders,
        mapper_bindings,
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "extract/tests/no_object_mutation_literal.rs"]
mod no_object_mutation_literal;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "extract_value_flow/identifier_provenance_demand_tests.rs"]
mod identifier_provenance_demand_tests;
