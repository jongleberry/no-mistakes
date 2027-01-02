mod native_resources;

include!("builder_workflow_topology.rs");

fn with_observer_and_timing<T>(
    observer: Option<std::sync::Arc<crate::diagnostics::InvocationObserver>>,
    kind: crate::diagnostics::TimingKind,
    operation: impl FnOnce() -> T,
) -> T {
    crate::diagnostics::with_observer(observer, || {
        crate::diagnostics::with_timing_kind(kind, operation)
    })
}

fn collect_unless_timed_out<T: Default>(collect: impl FnOnce() -> T) -> T {
    collect_unless_timed_out_or(T::default(), collect)
}

fn collect_unless_timed_out_or<T>(timed_out: T, collect: impl FnOnce() -> T) -> T {
    if crate::invocation::check_timeout().is_err() {
        timed_out
    } else {
        collect()
    }
}

/// Collect the domain-specific edge kinds that follow the core import, symbol,
/// workspace, and test relationships. Independent kinds collect `Vec<Edge>`
/// in parallel and merge on this thread so public graph output stays stable.
fn collect_remaining_edges(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    playwright_snapshot: Option<&crate::codebase::ts_source::VisiblePathSnapshot>,
    facts: Option<&dyn TsFactLookup>,
    (resolution, generated_lookup): (EdgeResolutionContext<'_>, &GeneratedSourceLookup<'_>),
    maps: EdgeMaps<'_>,
) -> Result<Vec<crate::codebase::dotnet::DotnetSolutionDiagnostic>> {
    let EdgeMaps {
        supplemental_references,
        test_plan_queue_edges,
        forward,
        resource_edge_details,
        selector_import_sites,
        resource_diagnostics,
        playwright_navigations,
        callable_export_resolutions: _,
        module_files: _,
        resolved_call_sites: _,
        assertion_call_sites: _,
        call_execution: _,
        opaque_external_members: _,
        call_prerequisites: _,
        class_declarations: _,
    } = maps;
    let resolver = resolution.resolver;
    let session = resolution.session;
    let root = edge_inputs.root;
    let plan = edge_inputs.plan;
    let graph_files = edge_inputs.graph_files;
    let config_options = edge_inputs.config_options;
    let default_ci = crate::config::v2::schema::CiConfig::default();
    let ci = config_options
        .map(|options| &options.ci)
        .unwrap_or(&default_ci);
    let parsed_workflows = (plan.ci || plan.workflow_topology).then(|| {
        parsed_workflows_for_graph(
            root,
            graph_files.all(),
            ci,
            edge_inputs
                .workflow_documents
                .map(|prepared| prepared.documents()),
        )
    });

    crate::invocation::check_timeout()?;
    let sources = resolution.sources;
    let dotnet = prepare_dotnet_http_facts(edge_inputs, sources);
    let swift = prepare_swift_http_facts(edge_inputs, sources);
    let edge_inputs = &GraphEdgeBuildInputs {
        route_projection: edge_inputs.route_projection.clone(),
        dotnet_facts: edge_inputs.dotnet_facts.or(dotnet.as_ref()),
        swift_facts: edge_inputs.swift_facts.or(swift.as_ref()),
        interner: edge_inputs.interner.clone(),
        ..*edge_inputs
    };
    let independent = collect_independent_remaining_edges(edge_inputs, facts, session, sources);
    let dotnet_diagnostics = merge_independent_remaining_edges(forward, independent);

    crate::invocation::check_timeout()?;
    crate::perf_trace::trace("graph.generated_sources", || {
        if plan.generated_sources {
            if let Some(options) = config_options {
                merge_edges(
                    forward,
                    collect_generated_source_edges(
                        root,
                        &options.generated_sources,
                        graph_files,
                        Some(generated_lookup),
                        &edge_inputs.interner,
                    ),
                );
            }
        }
    });
    crate::invocation::check_timeout()?;
    crate::perf_trace::trace("graph.ci", || {
        if plan.ci {
            add_ci_edges(
                root,
                graph_files.all(),
                parsed_workflows
                    .as_ref()
                    .expect("CI graph plan prepares parsed workflows"),
                forward,
                session.interner(),
                Some(sources),
            );
        }
    });
    crate::invocation::check_timeout()?;
    crate::perf_trace::trace("graph.workflow_topology", || {
        if plan.workflow_topology {
            let parsed = parsed_workflows
                .as_ref()
                .expect("workflow topology graph plan prepares parsed workflows");
            let topology =
                workflow_topology_for_graph(root, ci, parsed, edge_inputs.workflow_documents);
            merge_edges(
                forward,
                collect_workflow_topology_edges(
                    root,
                    graph_files.all(),
                    ci,
                    parsed,
                    &topology,
                    session.interner(),
                    Some(sources),
                ),
            );
        }
    });

    crate::invocation::check_timeout()?;
    let fact_domain = collect_fact_domain_remaining_edges(edge_inputs, facts, resolver, session)?;
    merge_fact_domain_remaining_edges(
        forward,
        test_plan_queue_edges,
        resource_edge_details,
        resource_diagnostics,
        selector_import_sites,
        supplemental_references,
        fact_domain,
    );

    crate::invocation::check_timeout()?;
    crate::perf_trace::trace("graph.playwright_routes", || -> Result<()> {
        if plan.playwright_routes || plan.playwright_integration_routes {
            let snapshot = require_playwright_route_snapshot(playwright_snapshot)?;
            let scope = crate::codebase::playwright_hooks::PlaywrightGraphScope {
                navigation_lowering: Some((session, sources.as_ref())),
                ..edge_inputs.playwright_settings
            };
            let routes = (crate::codebase::playwright_hooks::hooks().route_edges)(
                root,
                edge_inputs.config_path,
                graph_files.all(),
                facts,
                (snapshot, edge_inputs.tsconfig, edge_inputs.tsconfig_catalog),
                scope,
                &edge_inputs.interner,
            );
            merge_edges(forward, routes.edges);
            playwright_navigations.extend(routes.navigations);
        }
        Ok(())
    })?;
    crate::invocation::check_timeout()?;
    crate::perf_trace::trace("graph.language_frontends", || {
        if plan.resources {
            native_resources::merge(edge_inputs, session, sources, forward);
        }
        if edge_inputs.plan.collects_language_frontends() {
            merge_language_frontend_edges(edge_inputs, facts, session, sources, forward, supplemental_references);
        }
    });
    crate::invocation::check_timeout()?;
    Ok(dotnet_diagnostics)
}
