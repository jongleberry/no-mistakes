#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TsFactPlan {
    pub module_bindings: bool,
    /// Opt-in finite literal argument summaries for call-policy predicates.
    pub call_arguments: bool,
    /// Opt-in lexical call-execution exclusions for assertion ownership.
    pub call_eligibility: bool,
    pub builtin_receivers: bool,
    pub imports: bool,
    pub function_calls: bool,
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
    pub call_sites: bool,
    pub resources: bool,
    pub symbols: bool,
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
}

impl TsFactPlan {
    pub fn include(&mut self, other: Self) {
        self.module_bindings |= other.module_bindings;
        self.call_arguments |= other.call_arguments;
        self.call_eligibility |= other.call_eligibility;
        self.builtin_receivers |= other.builtin_receivers;
        self.imports |= other.imports;
        self.function_calls |= other.function_calls;
        self.value_flow |= other.value_flow;
        self.identifier_provenance |= other.identifier_provenance;
        self.scoped_transaction_handles |= other.scoped_transaction_handles;
        self.held_client_facts |= other.held_client_facts;
        self.per_item_calls |= other.per_item_calls;
        self.call_sites |= other.call_sites;
        self.resources |= other.resources;
        self.symbols |= other.symbols;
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
    }

    pub(crate) fn needs_value_flow(self) -> bool {
        self.value_flow
            || self.identifier_provenance
            || self.scoped_transaction_handles
            || self.held_client_facts
            || self.effect_calls
            || self.per_item_calls
    }

    pub(crate) fn needs_import_facts(self) -> bool {
        self.imports || self.function_calls || self.call_eligibility || self.needs_value_flow()
    }

    pub fn imports() -> Self {
        Self {
            imports: true,
            function_calls: true,
            symbols: false,
            ..Self::default()
        }
    }

    pub fn imports_and_symbols() -> Self {
        Self {
            imports: true,
            function_calls: true,
            symbols: true,
            ..Self::default()
        }
    }

    pub fn is_empty(self) -> bool {
        !self.module_bindings
            && !self.call_arguments
            && !self.call_eligibility
            && !self.builtin_receivers
            && !self.imports
            && !self.function_calls
            && !self.value_flow
            && !self.identifier_provenance
            && !self.scoped_transaction_handles
            && !self.held_client_facts
            && !self.per_item_calls
            && !self.call_sites
            && !self.resources
            && !self.never_reexports
            && !self.component_spreads
            && !self.symbols
            && !self.source
            && !self.route_refs
            && !self.backend_routes
            && !self.queue_usage
            && !self.queue_factory
            && !self.queue_project
            && !self.http_calls
            && !self.project_http_calls
            && !self.process_spawns
            && !self.server_routes
            && !self.react
            && !self.effect_calls
            && !self.rsc_environment
            && !self.trpc_router
            && !self.trpc_calls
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
    }
}

include!("plan_covers.rs");
