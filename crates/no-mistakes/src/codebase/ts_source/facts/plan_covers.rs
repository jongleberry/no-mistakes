impl TsFactPlan {
    pub fn covers(self, required: Self) -> bool {
        self.covers_module_facts(required)
            & self.covers_syntax_facts(required)
            & self.covers_call_facts(required)
            & self.covers_cross_file_facts(required)
            & self.covers_runtime_facts(required)
    }

    fn covers_module_facts(self, required: Self) -> bool {
        (!required.source_facts || self.source_facts)
            && (!required.module_bindings || self.module_bindings || self.call_arguments)
            && (!required.vitest_mock_boundaries || self.vitest_mock_boundaries)
            && (!required.module_reads || self.module_reads)
            && (!required.imports || self.imports)
            && (!required.symbols || self.symbols)
            && (!required.member_reads || self.member_reads)
            && (!required.module_initialization || self.module_initialization)
            && (!required.source || self.source)
    }

    fn covers_syntax_facts(self, required: Self) -> bool {
        (!required.call_arguments || self.call_arguments)
            && (!required.call_eligibility || self.call_eligibility)
            && (!required.builtin_receivers || self.builtin_receivers)
            && (!required.function_calls || self.function_calls)
            && (!required.symbol_references || self.symbol_references)
            && (!required.string_literals || self.string_literals)
            && (!required.erased_imports || self.erased_imports)
            && (!required.static_calls || self.static_calls)
            && (!required.sql_relations || self.sql_relations)
    }

    fn covers_call_facts(self, required: Self) -> bool {
        (!required.value_flow || self.needs_value_flow())
            && (!required.identifier_provenance || self.identifier_provenance)
            && (!required.scoped_transaction_handles || self.scoped_transaction_handles)
            && (!required.held_client_facts || self.held_client_facts)
            && (!required.per_item_calls || self.per_item_calls || self.query_chunk_proofs)
            && (!required.query_chunk_proofs || self.query_chunk_proofs)
            && (!required.recursion_facts || self.recursion_facts)
            && (!required.call_sites || self.call_sites)
            && (!required.resources || self.resources)
    }

    fn covers_cross_file_facts(self, required: Self) -> bool {
        (!required.route_refs || self.route_refs)
            && (!required.backend_routes || self.backend_routes)
            && (!required.queue_usage || self.queue_usage)
            && (!required.queue_factory || self.queue_factory)
            && (!required.queue_project || self.queue_project)
            && (!required.server_routes || self.server_routes)
            && (!required.never_reexports || self.never_reexports)
            && (!required.component_spreads || self.component_spreads)
            && (!required.kafka_ts || self.kafka_ts)
    }

    fn covers_runtime_facts(self, required: Self) -> bool {
        (!required.http_calls || self.http_calls)
            && (!required.project_http_calls || self.project_http_calls)
            && (!required.process_spawns || self.process_spawns)
            && (!required.react || self.react)
            && (!required.effect_calls || self.effect_calls)
            && (!required.rsc_environment || self.rsc_environment)
            && (!required.trpc_router || self.trpc_router)
            && (!required.trpc_calls || self.trpc_calls)
            && (!required.playwright_navigation || self.playwright_navigation)
            && (!required.next_mappings || self.next_mappings)
    }
}
