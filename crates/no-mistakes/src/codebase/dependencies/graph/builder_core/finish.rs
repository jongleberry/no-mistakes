{
        let builder_core_components::EdgeBuildState {
            supplemental_references,
            mut forward,
            selector_import_sites,
            resource_edge_details,
            resource_diagnostics,
            playwright_navigations,
            module_files,
            callable_export_resolutions,
            mut resolved_call_sites,
            assertion_call_sites,
            opaque_external_members,
            call_prerequisites,
            call_execution,
            class_declarations,
        } = edge_state;
        crate::invocation::check_timeout()?;
        let call_interner = edge_inputs.interner.clone();
        let mut callable_nodes = if plan.calls {
            files.iter()
                .flat_map(|path| {
                    facts
                        .and_then(|facts| facts.get_ts_facts(path))
                        .into_iter()
                        .flat_map({
                            let interner = call_interner.clone();
                            move |file| {
                                let interner = interner.clone();
                                let mut ids_by_scope: FxHashMap<&str, Vec<_>> = fx_map();
                                for (id, scope) in &file.callable_scope_ids {
                                    ids_by_scope.entry(scope.as_str()).or_default().push(*id);
                                }
                                file.callable_scopes.iter().flat_map(move |scope| {
                                    match ids_by_scope.get(scope.as_str()).map(Vec::as_slice) {
                                        None | Some([]) => {
                                            vec![NodeId::symbol_in(&interner, path, scope)]
                                        }
                                        Some(ids) => ids
                                            .iter()
                                            .map(|id| NodeId::callable_in(&interner, path, scope, *id))
                                            .collect(),
                                    }
                                })
                            }
                        })
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let mut native_unknowns = fx_map();
        let mut native_syntax_gaps = fx_map();
        let mut csharp_files = fx_map();
        if plan.needs_native_calls() {
            collect_native_call_edges(
                &edge_inputs,
                &edge_sources,
                NativeCallOutputs {
                    forward: &mut forward,
                    callable_nodes: &mut callable_nodes,
                    resolved_call_sites: &mut resolved_call_sites,
                    native_unknowns: &mut native_unknowns,
                    csharp_files: &mut csharp_files,
                    native_syntax_gaps: &mut native_syntax_gaps,
                    parse_errors: &mut fact_diagnostics.parse_errors,
                },
            );
        }
        callable_nodes.extend(entry_point_nodes(&resolved_call_sites, &call_interner));
        callable_nodes.sort();
        callable_nodes.dedup();
        let mut callable_nodes_by_file: FxHashMap<PathBuf, Vec<NodeId>> = fx_map();
        for node in &callable_nodes {
            if let NodeId::Symbol { file, .. } = node {
                callable_nodes_by_file
                    .entry(file.as_ref().to_path_buf())
                    .or_default()
                    .push(node.clone());
            }
        }
        // Offset-based occurrence lookups require callbacks and direct calls in source order.
        sort_resolved_call_sites(&mut resolved_call_sites);
        let call_sites_by_file = index_sorted_call_sites_by_file(&resolved_call_sites);
        let rust_names = rust_test_facts::rust_names(&edge_inputs, &session);
        let rust_test_facts = if plan.rust_test_facts {
            crate::perf_trace::trace("graph.rust_test_facts", || {
                let (facts, edges) = rust_test_facts::collect(
                    root, graph_files.all(), &edge_sources, &edge_inputs.interner,
                    plan.rust_test_plan || plan.rust_impact, defer_fixtures, graph_files.linked_inputs.as_deref(),
                );
                merge_edges(&mut forward, edges);
                facts.with_name_links(&edge_inputs, rust_names.as_ref(), &forward)
            })
        } else {
            Default::default()
        };
        let angular = if plan.angular_replacements || plan.angular_workspace {
            crate::perf_trace::trace("graph.angular_replacements", || {
                let workspace = crate::codebase::angular_workspace::load(
                    root,
                    graph_files.resource_candidates().iter().chain(graph_files.all()),
                    &edge_sources,
                );
                let (data, edges) = AngularGraphData::collect(
                    workspace,
                    &forward,
                    &edge_inputs.interner,
                    plan.angular_replacements,
                );
                merge_seeded_edges(&mut forward, edges);
                data
            })
        } else {
            AngularGraphData::default()
        };
        let dotnet_configured_projects = config_options
            .filter(|_| plan.dotnet)
            .into_iter()
            .flat_map(|options| &options.dotnet_projects)
            .map(|project| {
                (
                    crate::codebase::ts_resolver::normalize_path(
                        &no_mistakes_invocation::RepoPath::resolve_os_path(root, &project.project),
                    ),
                    project.test,
                )
            })
            .collect();
        let mut dotnet_solution_errors = config_options
            .filter(|_| plan.dotnet || plan.csharp_calls)
            .map(|options| options.dotnet_solution_errors.clone())
            .unwrap_or_default();
        let mut dotnet_project_diagnostics = if plan.dotnet { dotnet_diagnostics } else { Vec::new() };
        if plan.dotnet || plan.csharp_calls {
            dotnet_solution_errors
                .sort_by(|left, right| (&left.path, &left.message).cmp(&(&right.path, &right.message)));
            dotnet_solution_errors.dedup();
            dotnet_project_diagnostics
                .sort_by(|left, right| (&left.path, &left.message).cmp(&(&right.path, &right.message)));
            dotnet_project_diagnostics.dedup();
        }
        let mut graph = Self {
            root: root.to_path_buf(),
            rust_test_facts: rust_test_facts.with_shared_files(rust_names.as_ref()),
            dotnet_configured_projects,
            dotnet_solution_errors,
            dotnet_project_diagnostics,
            edges: edge_index_from_forward_map(forward),
            edge_roles,
            callable_nodes_by_file,
            callable_export_resolutions,
            module_files,
            resolved_call_sites,
            assertion_call_sites,
            call_execution,
            opaque_external_members,
            call_prerequisites,
            class_declarations,
            class_ancestry,
            call_sites_by_file,
            vitest_setup_projects: Vec::new(),
            playwright_owners: Default::default(),
            effective_edges: OnceLock::new(),
            test_runtime: OnceLock::new(),
            language_symbols: fact_diagnostics.language_symbols,
            implicit_initializers: fact_diagnostics.implicit_initializers,
            go: fact_diagnostics.go,
            swift_warnings: edge_inputs.swift_facts.map_or_else(Vec::new, |facts| crate::swift_api::collect_warnings(root, facts)),
            route_gaps: edge_inputs.route_projection.finish(),
            launch_gaps: fact_diagnostics.launch_gaps,
            name_gaps: fact_diagnostics.name_gaps,
            version_gaps: Self::visible_version_gaps(workspace, graph_files),
            native_unknowns,
            csharp_files,
            swift_package_files: edge_inputs.swift_facts
                .filter(|_| plan.needs_swift_calls())
                .into_iter()
                .flat_map(|facts| &facts.packages)
                .filter(|package| package.xcode.is_none())
                .flat_map(|package| package.targets.values())
                .flat_map(|target| target.members.iter().cloned())
                .collect(),
            native_syntax_gaps,
            supplemental_references,
            parse_errors: fact_diagnostics.parse_errors,
            component_scripts: fact_diagnostics.component_scripts,
            component_resource_gaps: fact_diagnostics.component_resource_gaps,
            skipped_http_helpers: fact_diagnostics.skipped_http_helpers,
            resource_edge_details,
            selector_import_sites,
            unresolved_playwright_projects: Vec::new(),
            browser_setting_warnings: Vec::new(),
            resource_diagnostics,
            plan_diagnostics: OnceLock::new(),
            playwright_navigations,
            plan_links: graph_files.linked_inputs.clone(),
            include_mapped_imports: plan.imports,
            import_targets,
            visible_files: graph_files.all_shared(),
            backend_route_files: collect_backend_route_files(&edge_inputs, &session),
            angular,
            root_mock_boundaries: fx_map(),
        };
        if plan.mock_boundaries {
            let mock_resolver = WorkspaceFallbackResolver::new(&resolver, workspace, graph_files);
            graph.project_root_mocks(&edge_inputs, facts, &mock_resolver);
        }
        if plan.assertion_owners {
            let applications = config_options.map(|options| options.assertion_owners.as_slice()).unwrap_or(&[]);
            let edges = (crate::codebase::testing_analysis::hooks().assertion_ownership_edges)(root, applications, &graph, facts.expect("ownership plan requires TS facts"))?;
            graph.append_canonical_edges(edges);
        }
        append_playwright_selector_edges(&mut graph, &edge_inputs, facts, playwright_snapshot)?;
        if let Some(issues) = edge_inputs.playwright_settings.unresolved {
            graph.unresolved_playwright_projects = issues.lock().unwrap().iter().cloned().collect();
        }
        record_graph_observability(&graph, &session);
        Ok(graph)
}
