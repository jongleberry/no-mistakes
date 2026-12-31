struct CoreIndependentEdges {
    imports: Vec<Edge>,
    edge_roles: EdgeRoles,
    import_targets: ImportTargetMap,
    route_imports: Vec<Edge>,
    workspace: Vec<Edge>,
    package: Vec<Edge>,
    assets: Vec<Edge>,
    symbols: (Vec<Edge>, SelectorImportSites),
    tests: Vec<Edge>,
    emitted_outputs: Vec<Edge>,
}

/// Import, route-import, workspace, package, asset, symbol, and test
/// collectors only read prepared inputs. Collect in parallel and merge on
/// the caller thread in the historical kind order.
fn collect_independent_core_edges(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    resolver: &dyn ImportResolution,
    session: &crate::codebase::analysis_session::AnalysisSession,
    parsed_imports: &ParsedImports<'_>,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
) -> CoreIndependentEdges {
    let observer = session.observer().cloned();
    let ((imports, route_imports), ((workspace_edges, package), (assets, (symbols, tests)))) =
        rayon::join(
            || {
                crate::diagnostics::with_observer(observer.clone(), || {
                    rayon::join(
                        || {
                            traced_parallel_edges(observer.clone(), "graph.imports", || {
                                collect_import_edges_for_core(
                                    edge_inputs,
                                    parsed_imports,
                                    resolver,
                                    workspace,
                                )
                            })
                        },
                        || {
                            traced_parallel_edges(observer.clone(), "graph.route_imports", || {
                                collect_route_import_edges_for_core(edge_inputs, facts, session)
                            })
                        },
                    )
                })
            },
            || {
                crate::diagnostics::with_observer(observer.clone(), || {
                    rayon::join(
                        || {
                            crate::diagnostics::with_observer(observer.clone(), || {
                                rayon::join(
                                    || {
                                        traced_parallel_edges(
                                            observer.clone(),
                                            "graph.workspace",
                                            || {
                                                collect_workspace_edges_for_core(
                                                    edge_inputs,
                                                    parsed_imports,
                                                    resolver,
                                                    workspace,
                                                )
                                            },
                                        )
                                    },
                                    || {
                                        traced_parallel_edges(
                                            observer.clone(),
                                            "graph.package",
                                            || {
                                                collect_package_edges_for_core(
                                                    edge_inputs,
                                                    workspace,
                                                )
                                            },
                                        )
                                    },
                                )
                            })
                        },
                        || {
                            crate::diagnostics::with_observer(observer.clone(), || {
                                rayon::join(
                                    || {
                                        traced_parallel_edges(
                                            observer.clone(),
                                            "graph.assets",
                                            || {
                                                collect_asset_edges_for_core(
                                                    edge_inputs,
                                                    parsed_imports,
                                                    resolver,
                                                )
                                            },
                                        )
                                    },
                                    || {
                                        crate::diagnostics::with_observer(observer.clone(), || {
                                            rayon::join(
                                                || {
                                                    traced_parallel_edges(
                                                        observer.clone(),
                                                        "graph.symbols",
                                                        || {
                                                            collect_symbol_edges_for_core(
                                                                edge_inputs,
                                                                facts,
                                                                resolver,
                                                                workspace,
                                                                session,
                                                            )
                                                        },
                                                    )
                                                },
                                                || {
                                                    traced_parallel_edges(
                                                        observer.clone(),
                                                        "graph.tests",
                                                        || {
                                                            collect_test_edges_for_core(
                                                                edge_inputs,
                                                                facts,
                                                                &WorkspaceFallbackResolver::new(
                                                                    resolver,
                                                                    workspace,
                                                                    edge_inputs.graph_files,
                                                                ),
                                                            )
                                                        },
                                                    )
                                                },
                                            )
                                        })
                                    },
                                )
                            })
                        },
                    )
                })
            },
        );
    let mut import_targets = imports.targets;
    let mut edge_roles = imports.edge_roles;
    merge_edge_roles_map(&mut edge_roles, workspace_edges.1);
    merge_edge_roles_map(&mut edge_roles, assets.1);
    for (path, specifiers, lines) in tests.manual_mocks {
        let extras = import_targets
            .entry(edge_inputs.interner.intern_path(path))
            .or_default()
            .extras_mut();
        extras.manual_mocks = specifiers;
        extras.unknown_mock_lines = lines;
    }
    let emitted_outputs = traced_parallel_edges(observer, "graph.emitted_outputs", || {
        collect_emitted_output_edges(edge_inputs)
    });
    CoreIndependentEdges {
        imports: imports.edges,
        edge_roles,
        import_targets,
        route_imports,
        workspace: workspace_edges.0,
        package,
        assets: assets.0,
        symbols,
        tests: tests.edges,
        emitted_outputs,
    }
}

fn traced_parallel_edges<T: Default + Send>(
    observer: Option<std::sync::Arc<crate::diagnostics::InvocationObserver>>,
    label: &'static str,
    collect: impl FnOnce() -> T + Send,
) -> T {
    with_observer_and_timing(observer, crate::diagnostics::TimingKind::Parallel, || {
        collect_unless_timed_out(|| crate::perf_trace::trace(label, collect))
    })
}

fn merge_independent_core_edges(forward: &mut EdgeMap, edges: CoreIndependentEdges) {
    merge_edges(forward, edges.imports);
    merge_edges(forward, edges.route_imports);
    merge_edges(forward, edges.workspace);
    merge_edges(forward, edges.package);
    merge_edges(forward, edges.assets);
    merge_edges(forward, edges.symbols.0);
    merge_edges(forward, edges.tests);
    merge_edges(forward, edges.emitted_outputs);
}
