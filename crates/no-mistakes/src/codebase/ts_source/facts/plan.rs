#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TsFactPlan {
    pub module_bindings: bool,
    pub vitest_mock_boundaries: bool,
    pub source_facts: bool,
    /// What each whole-module load reads, without the rest of `module_bindings`.
    pub module_reads: bool,
    /// Opt-in finite literal argument summaries for call-policy predicates.
    pub call_arguments: bool,
    /// Opt-in lexical call-execution exclusions for assertion ownership.
    pub call_eligibility: bool,
    pub builtin_receivers: bool,
    pub imports: bool,
    pub function_calls: bool,
    pub symbol_references: bool,
    /// Value provenance needed by canonical call and effect consumers.
    pub value_flow: bool,
    /// Opt-in scalar provenance consumed by SQL identifier proofs.
    #[doc(hidden)]
    pub identifier_provenance: bool,
    #[doc(hidden)]
    pub scoped_transaction_handles: bool,
    #[doc(hidden)]
    pub held_client_facts: bool,
    /// Per-item invocation positions, collected with canonical call facts.
    pub per_item_calls: bool,
    /// Query exemptions for matching slices and their mapped results.
    #[doc(hidden)]
    pub query_chunk_proofs: bool,
    /// Opt-in recursion guard and capped-cursor facts for `checkRecursion`.
    #[doc(hidden)]
    pub recursion_facts: bool,
    pub call_sites: bool,
    /// Static string values, for the `stringLiterals` query.
    pub string_literals: bool,
    /// Modules a file imports and uses only as types, for `resolve-check`.
    pub erased_imports: bool,
    /// Calls and their argument objects, for the `staticCallProperties` query.
    pub static_calls: bool,
    /// Relations of trusted SQL templates, for the `sqlRelations` query.
    pub sql_relations: bool,
    pub resources: bool,
    pub symbols: bool,
    /// Member paths read from other modules, and the modules that exports pass on,
    /// collected with `symbols` for `unique-exports`.
    pub member_reads: bool,
    pub module_initialization: bool,
    #[doc(hidden)]
    pub never_reexports: bool,
    #[doc(hidden)]
    pub component_spreads: bool,
    pub source: bool,
    pub route_refs: bool,
    pub backend_routes: bool,
    pub queue_usage: bool,
    pub queue_factory: bool,
    pub queue_project: bool,
    pub http_calls: bool,
    pub project_http_calls: bool,
    pub process_spawns: bool,
    pub server_routes: bool,
    pub react: bool,
    pub effect_calls: bool,
    pub rsc_environment: bool,
    pub trpc_router: bool,
    pub trpc_calls: bool,
    /// TS/JS Kafka producer/consumer/abstention facts for files in queue globs.
    pub kafka_ts: bool,
    /// What a Playwright spec can open through the code it uses.
    pub playwright_navigation: bool,
    pub next_mappings: bool,
}

impl TsFactPlan {
    pub fn include(&mut self, other: Self) {
        self.source_facts |= other.source_facts;
        self.module_bindings |= other.module_bindings;
        self.vitest_mock_boundaries |= other.vitest_mock_boundaries;
        self.module_reads |= other.module_reads;
        self.call_arguments |= other.call_arguments;
        self.call_eligibility |= other.call_eligibility;
        self.builtin_receivers |= other.builtin_receivers;
        self.imports |= other.imports;
        self.function_calls |= other.function_calls;
        self.symbol_references |= other.symbol_references;
        self.value_flow |= other.value_flow;
        self.identifier_provenance |= other.identifier_provenance;
        self.scoped_transaction_handles |= other.scoped_transaction_handles;
        self.held_client_facts |= other.held_client_facts;
        self.per_item_calls |= other.per_item_calls;
        self.query_chunk_proofs |= other.query_chunk_proofs;
        self.recursion_facts |= other.recursion_facts;
        self.call_sites |= other.call_sites;
        self.string_literals |= other.string_literals;
        self.erased_imports |= other.erased_imports;
        self.static_calls |= other.static_calls;
        self.sql_relations |= other.sql_relations;
        self.resources |= other.resources;
        self.symbols |= other.symbols;
        self.member_reads |= other.member_reads;
        self.module_initialization |= other.module_initialization;
        self.never_reexports |= other.never_reexports;
        self.component_spreads |= other.component_spreads;
        self.source |= other.source;
        self.route_refs |= other.route_refs;
        self.backend_routes |= other.backend_routes;
        self.queue_usage |= other.queue_usage;
        self.queue_factory |= other.queue_factory;
        self.queue_project |= other.queue_project;
        self.http_calls |= other.http_calls;
        self.project_http_calls |= other.project_http_calls;
        self.process_spawns |= other.process_spawns;
        self.server_routes |= other.server_routes;
        self.react |= other.react;
        self.effect_calls |= other.effect_calls;
        self.rsc_environment |= other.rsc_environment;
        self.trpc_router |= other.trpc_router;
        self.trpc_calls |= other.trpc_calls;
        self.kafka_ts |= other.kafka_ts;
        self.playwright_navigation |= other.playwright_navigation;
        self.next_mappings |= other.next_mappings;
    }

    pub(crate) fn needs_value_flow(self) -> bool {
        self.value_flow
            || self.identifier_provenance
            || self.scoped_transaction_handles
            || self.held_client_facts
            || self.effect_calls
            || self.per_item_calls
            || self.query_chunk_proofs
            || self.recursion_facts
    }

    pub(crate) fn needs_import_facts(self) -> bool {
        self.imports
            || self.function_calls
            || self.symbol_references
            || self.call_eligibility
            || self.resources
            || self.needs_value_flow()
    }

    pub fn imports() -> Self {
        Self {
            imports: true,
            ..Self::default()
        }
    }

    pub fn imports_and_symbols() -> Self {
        Self {
            imports: true,
            symbols: true,
            ..Self::default()
        }
    }

    pub fn is_empty(self) -> bool {
        self == Self::default()
    }

    pub fn has_domain_facts(self) -> bool {
        self.route_refs
            || self.backend_routes
            || self.queue_usage
            || self.queue_factory
            || self.queue_project
            || self.http_calls
            || self.project_http_calls
            || self.process_spawns
            || self.server_routes
            || self.rsc_environment
            || self.trpc_router
            || self.trpc_calls
            || self.kafka_ts
    }
}

include!("plan_covers.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "plan_tests.rs"]
mod tests;
