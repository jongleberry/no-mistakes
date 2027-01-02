include!("export_scope.rs");

fn allowed_requests_language_frontends(allowed: &HashSet<EdgeKind>) -> bool {
    [
        EdgeKind::PythonImport,
        EdgeKind::PythonReference,
        EdgeKind::GoImport,
        EdgeKind::GoReference,
        EdgeKind::GoImplements,
        EdgeKind::RustUse,
        EdgeKind::RustMod,
        EdgeKind::RustReexport,
        EdgeKind::RustPackage,
        EdgeKind::RubyRequire,
        EdgeKind::RubyReference,
        EdgeKind::PhpUse,
        EdgeKind::PhpReference,
        EdgeKind::PhpPackage,
        EdgeKind::JavaImport,
        EdgeKind::JavaReference,
        EdgeKind::KotlinImport,
        EdgeKind::KotlinReference,
        EdgeKind::ElixirImport,
        EdgeKind::ElixirReference,
        EdgeKind::DartImport,
        EdgeKind::DartReference,
    ]
    .into_iter()
    .any(|kind| allowed.contains(&kind))
}

fn graph_plan_needs_config(plan: GraphBuildPlan) -> bool {
    plan.assertion_owners
        || (plan.value_import_selectors && !plan.calls)
        || plan.needs_native_calls()
        || plan.ci
        || plan.workflow_topology
        || plan.routes
        || plan.queues
        || plan.http
        || plan.tests
        || plan.resources
        || plan.generated_sources
        || plan.dotnet
        || plan.swift
        || plan.terraform
        || plan.language_frontends
        || plan.trpc
        || plan.rust_test_plan
}

// Selector-only graphs normally need no eager TS pass. Prepared analyses
// supply their own facts. A standalone graph only needs the config files.
fn standalone_mapping_paths(
    plan: GraphBuildPlan,
    files: &GraphFiles,
    facts: Option<&dyn TsFactLookup>,
) -> Vec<PathBuf> {
    if !plan.playwright_selectors || plan.playwright_routes || facts.is_some() {
        return Vec::new();
    }
    files
        .indexable()
        .iter()
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    crate::codebase::config::NEXT_CONFIG_NAMES.contains(&name)
                        || no_mistakes_playwright::sveltekit::SVELTE_CONFIG_NAMES.contains(&name)
                })
        })
        .cloned()
        .collect()
}

fn effective_ts_fact_plan(
    plan: GraphBuildPlan,
    options: Option<&GraphConfigOptions>,
) -> TsFactPlan {
    let mut fact_plan = plan.ts_fact_plan();
    let route_refs_configured = options.is_some_and(route_ref_facts_configured);
    let route_backend_configured = options.is_some_and(route_backend_facts_configured);
    let http_configured = options.is_some_and(http_facts_configured);
    let queue_configured = options.is_some_and(queue_facts_configured);

    fact_plan.route_refs &= route_refs_configured;
    fact_plan.backend_routes &= route_backend_configured || http_configured;
    fact_plan.http_calls &= http_configured;
    fact_plan.project_http_calls =
        options.is_some_and(|options| project_http_calls_configured(plan, options));
    // `import("client").Name` is recorded on module facts. The HTTP plan names
    // that type link instead of treating the file as an unknown importer.
    fact_plan.module_bindings |= fact_plan.project_http_calls;
    fact_plan.symbols = plan.symbols
        || plan.symbol_import_selectors
        || plan.barrel_reexport_selectors
        || plan.never_reexports
        || plan.component_spreads
        || (plan.queues && queue_configured);
    fact_plan.queue_usage &= queue_configured;
    fact_plan.queue_factory &= queue_configured;
    fact_plan.queue_project &= queue_configured || options.is_some_and(|o| o.plan_project_queues || o.project_queues_configured);
    fact_plan.kafka_ts =
        plan.queues && options.is_some_and(|o| !o.queue_enqueues.is_empty() || !o.queue_workers.is_empty());
    let trpc_configured = options.is_some_and(trpc_facts_configured);
    fact_plan.trpc_router &= trpc_configured;
    fact_plan.trpc_calls &= trpc_configured;
    fact_plan.imports |= fact_plan.trpc_router
        || (plan.generated_sources && options.is_some_and(|o| !o.generated_sources.is_empty()));
    fact_plan.next_mappings |= options.is_some_and(|o| {
        o.next_metadata_active || (plan.routes && !o.next_metadata_apps.is_empty() && o.project_route_globset.is_some())
    });
    fact_plan.server_routes = options.is_some_and(|options| {
        options.project_route_globset.is_some()
            && (plan.routes
                || plan.swift
                || fact_plan.project_http_calls
                || (plan.http
                    && (!options.rust_packages.is_empty() || !options.dotnet_projects.is_empty())))
    });
    fact_plan
}

impl GraphBuildPlan {
    /// Reverse walks need the full fact index even when the plan is import-only.
    pub fn collect_eager_graph_facts(
        self,
        include_check_plan: bool,
        needs_reverse_graph: bool,
    ) -> bool {
        !include_check_plan && (!self.is_lazy_import_plan() || needs_reverse_graph)
    }
}
