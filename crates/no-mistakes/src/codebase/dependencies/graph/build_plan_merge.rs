impl GraphBuildPlan {
    pub(super) fn collects_language_frontends(&self) -> bool {
        self.language_frontends || self.queues || self.routes
    }

    pub fn include(&mut self, other: Self) {
        self.include_call_analysis(other);
        self.imports |= other.imports;
        self.import_roles |= other.import_roles;
        self.jsdoc_imports |= other.jsdoc_imports;
        self.injected_require |= other.injected_require;
        self.route_imports |= other.route_imports;
        self.workspace |= other.workspace;
        self.emitted_outputs |= other.emitted_outputs;
        self.runtime_workspace_entries |= other.runtime_workspace_entries;
        self.package |= other.package;
        self.tests |= other.tests;
        self.markdown |= other.markdown;
        self.ci |= other.ci;
        self.workflow_topology |= other.workflow_topology;
        self.recall_route_matching |= other.recall_route_matching;
        self.routes |= other.routes;
        self.queues |= other.queues;
        self.playwright_routes |= other.playwright_routes;
        self.playwright_integration_routes |= other.playwright_integration_routes;
        self.playwright_selectors |= other.playwright_selectors;
        self.http |= other.http;
        self.process |= other.process;
        self.assets |= other.assets;
        self.resources |= other.resources;
        self.generated_sources |= other.generated_sources;
        self.angular_replacements |= other.angular_replacements;
        self.angular_workspace |= other.angular_workspace;
        self.react |= other.react;
        self.jsx_renders |= other.jsx_renders;
        self.symbols |= other.symbols;
        self.never_reexports |= other.never_reexports;
        self.component_spreads |= other.component_spreads;
        self.symbol_import_selectors |= other.symbol_import_selectors;
        self.barrel_reexport_selectors |= other.barrel_reexport_selectors;
        self.vitest_barrel_runtime |= other.vitest_barrel_runtime;
        self.dotnet |= other.dotnet;
        self.swift |= other.swift;
        self.terraform |= other.terraform;
        self.language_frontends |= other.language_frontends;
        self.rust_test_facts |= other.rust_test_facts;
        self.rust_test_plan |= other.rust_test_plan;
        self.rust_impact |= other.rust_impact;
        self.correspondence_frontends |= other.correspondence_frontends;
        self.trpc |= other.trpc;
    }

    fn include_call_analysis(&mut self, other: Self) {
        self.assertion_owners |= other.assertion_owners;
        self.builtin_receivers |= other.builtin_receivers;
        self.calls |= other.calls;
        let left_traversal =
            effective_native_traversal(self.needs_native_calls(), self.native_call_traversal);
        let right_traversal =
            effective_native_traversal(other.needs_native_calls(), other.native_call_traversal);
        self.rust_calls |= other.rust_calls;
        self.csharp_calls |= other.csharp_calls;
        self.swift_calls |= other.swift_calls;
        self.native_calls |= other.native_calls;
        self.native_call_traversal = merge_native_traversal(left_traversal, right_traversal);
        self.mock_boundaries |= other.mock_boundaries;
        self.vitest_mock_boundaries |= other.vitest_mock_boundaries;
        self.effect_selectors |= other.effect_selectors;
        self.call_module_lookup |= other.call_module_lookup;
        self.value_import_selectors |= other.value_import_selectors;
        self.identifier_provenance |= other.identifier_provenance;
        self.scoped_transaction_handles |= other.scoped_transaction_handles;
        self.held_client_facts |= other.held_client_facts;
        self.extends |= other.extends;
    }
}

fn effective_native_traversal(
    enabled: bool,
    traversal: Option<CallTraversal>,
) -> Option<CallTraversal> {
    enabled.then(|| traversal.unwrap_or(CallTraversal::Direct))
}

fn merge_native_traversal(
    left: Option<CallTraversal>,
    right: Option<CallTraversal>,
) -> Option<CallTraversal> {
    match (left, right) {
        (None, other) | (other, None) => other,
        (Some(CallTraversal::Transitive), _) | (_, Some(CallTraversal::Transitive)) => {
            Some(CallTraversal::Transitive)
        }
        (Some(CallTraversal::Direct), _) | (_, Some(CallTraversal::Direct)) => {
            Some(CallTraversal::Direct)
        }
        (Some(CallTraversal::File), Some(CallTraversal::File)) => Some(CallTraversal::File),
    }
}
