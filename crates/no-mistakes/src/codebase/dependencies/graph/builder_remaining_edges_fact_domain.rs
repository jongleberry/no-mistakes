struct FactDomainRemainingEdges {
    routes: Vec<Edge>,
    queues: Vec<Edge>,
    trpc: Vec<Edge>,
    http_process: (Vec<Edge>, Vec<Edge>),
    react: Vec<Edge>,
    resources: Option<ResourceEdgeBatch>,
}

/// Collectors share prepared facts. Resource expansion also reads bundled
/// HTML from the session source store.
/// Collect their edges in parallel and merge on the caller thread.
fn collect_fact_domain_remaining_edges(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    resolver: &dyn ImportResolution,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> Result<FactDomainRemainingEdges> {
    let observer = session.observer().cloned();
    let timing_kind = crate::diagnostics::TimingKind::Parallel;
    let ((routes, queues), (http_process, (react, resources))) = rayon::join(
        || {
            crate::diagnostics::with_observer(observer.clone(), || {
                rayon::join(
                    || {
                        with_observer_and_timing(observer.clone(), timing_kind, || {
                            collect_unless_timed_out(|| {
                                crate::perf_trace::trace("graph.routes", || {
                                    collect_route_edges_for_plan(
                                        edge_inputs,
                                        facts,
                                        resolver,
                                        session,
                                    )
                                })
                            })
                        })
                    },
                    || {
                        with_observer_and_timing(observer.clone(), timing_kind, || {
                            collect_unless_timed_out(|| {
                                crate::perf_trace::trace("graph.queues", || {
                                    collect_queue_edges_for_plan(edge_inputs, facts, resolver, session)
                                })
                            })
                        })
                    },
                )
            })
        },
        || {
            crate::diagnostics::with_observer(observer.clone(), || {
                rayon::join(
                    || {
                        with_observer_and_timing(observer.clone(), timing_kind, || {
                            collect_unless_timed_out(|| {
                                crate::perf_trace::trace("graph.http_process", || {
                                    collect_http_process_edges(edge_inputs, facts, session)
                                })
                            })
                        })
                    },
                    || {
                        crate::diagnostics::with_observer(observer.clone(), || {
                            rayon::join(
                                || {
                                    with_observer_and_timing(observer.clone(), timing_kind, || {
                                        collect_unless_timed_out(|| {
                                            crate::perf_trace::trace("graph.react", || {
                                                collect_react_edges_for_plan(edge_inputs, facts, resolver)
                                            })
                                        })
                                    })
                                },
                                || {
                                    with_observer_and_timing(observer.clone(), timing_kind, || {
                                        collect_unless_timed_out_or(Ok(None), || {
                                            crate::perf_trace::trace("graph.resources", || {
                                                collect_resource_edges_for_plan(edge_inputs, facts, resolver, session)
                                            })
                                        })
                                    })
                                },
                            )
                        })
                    },
                )
            })
        },
    );
    Ok(FactDomainRemainingEdges {
        routes,
        queues,
        trpc: collect_trpc_edges_for_plan(edge_inputs, facts, resolver),
        http_process,
        react,
        resources: resources?,
    })
}

fn merge_fact_domain_remaining_edges(
    forward: &mut EdgeMap,
    resource_edge_details: &mut ResourceEdgeDetails,
    resource_diagnostics: &mut Vec<ResourceGraphDiagnostic>,
    sites: &mut SelectorImportSites,
    supplemental: &mut FxHashSet<Edge>,
    edges: FactDomainRemainingEdges,
) {
    merge_edges(forward, edges.routes);
    merge_edges(forward, edges.queues);
    merge_edges(forward, edges.trpc);
    merge_edges(forward, edges.http_process.0);
    supplemental.extend(edges.http_process.1.iter().cloned());
    merge_edges(forward, edges.http_process.1);
    merge_edges(forward, edges.react);
    if let Some(((resource_edges, details, diagnostics), eager)) = edges.resources {
        sites.vitest_initialization.eager_imports.extend(eager);
        merge_edges(forward, resource_edges);
        merge_resource_edge_details(resource_edge_details, details);
        resource_diagnostics.extend(diagnostics);
        resource_diagnostics.sort();
        resource_diagnostics.dedup();
    }
}

fn collect_route_edges_for_plan(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    resolver: &dyn ImportResolution,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> Vec<Edge> {
    if !edge_inputs.plan.routes
        && !edge_inputs.config_options.is_some_and(|options| {
            project_http_calls_configured(edge_inputs.plan, options)
        })
    {
        return Vec::new();
    }
    collect_route_edges_with_graph_files(
        edge_inputs.root,
        RouteGraphResolution {
            route_projection: edge_inputs.route_projection.clone(),
            tsconfig: edge_inputs.tsconfig,
            tsconfig_catalog: edge_inputs.tsconfig_catalog,
            session,
            plan: edge_inputs.plan,
            dotnet_facts: edge_inputs.dotnet_facts,
            swift_facts: edge_inputs.swift_facts,
        },
        resolver,
        edge_inputs.graph_files,
        facts,
        edge_inputs.config_options,
        &edge_inputs.interner,
    )
}
fn collect_queue_edges_for_plan(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    resolver: &dyn ImportResolution,
    session: &AnalysisSession,
) -> Vec<Edge> {
    if !edge_inputs.plan.queues {
        return Vec::new();
    }
    let mut edges = collect_queue_edges(
        edge_inputs.root,
        resolver,
        edge_inputs.graph_files,
        facts,
        edge_inputs.config_options,
        &edge_inputs.interner,
        &graph_edge_sources(session, edge_inputs),
    );
    append_project_queue_edges(edge_inputs, facts, resolver, &mut edges);
    edges
}

fn collect_react_edges_for_plan(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    resolver: &dyn ImportResolution,
) -> Vec<Edge> {
    if !edge_inputs.plan.react {
        return Vec::new();
    }
    collect_react_render_edges(
        edge_inputs.root,
        facts,
        edge_inputs.graph_files.indexable(),
        &edge_inputs.interner,
        ReactImports {
            resolver,
            workspace: edge_inputs.workspace,
            graph_files: edge_inputs.graph_files,
        },
    )
}

include!("builder_resource_edges.rs");
