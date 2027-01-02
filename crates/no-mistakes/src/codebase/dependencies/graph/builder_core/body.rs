{
        #[cfg(feature = "test-instrumentation")]
        value_flow_metrics::record_replacements(Default::default());
        session.record_work("graph.builds", 1);
        let root = edge_inputs.root;
        let plan = edge_inputs.plan;
        let graph_files = edge_inputs.graph_files;
        let config_options = edge_inputs.config_options;
        let resolver = graph_import_resolver(&edge_inputs, &session);
        let mut fact_plan = effective_ts_fact_plan(supplied_fact_policy.fact_demand(plan), config_options);
        let config_paths = standalone_mapping_paths(plan, graph_files, facts);
        let config_only = fact_plan.is_empty();
        fact_plan.next_mappings |= !config_paths.is_empty();
        let fact_context = || {
            let mut context = ts_fact_context_from_options(root, plan, config_options);
            context.set_visible_file_set(graph_files.visible_path_set());
            context
        };
        let owned_facts = if !fact_plan.is_empty() && facts.is_none() {
            Some(collect_ts_facts_with_session_and_context(&session,
                if config_only { &config_paths } else { graph_files.indexable() },
                fact_plan, &fact_context(),
            ))
        } else {
            None
        };
        crate::invocation::check_timeout()?;
        let fallback_facts = match facts {
            Some(primary) => {
                let covers_plan = primary.covers_ts_fact_plan(fact_plan);
                let universe_mismatch = primary
                    .graph_files()
                    .is_some_and(|files| !graph_files.matches_visible(files));
                let missing = if fact_plan.is_empty() {
                    Vec::new()
                } else {
                    graph_files.indexable().par_iter()
                        .filter(|path| primary.get_ts_facts(path).is_none())
                        .cloned()
                        .collect::<Vec<_>>()
                };
                match supplied_fact_policy {
                    SuppliedFactPolicy::RequireComplete | SuppliedFactPolicy::ScopedExports if !covers_plan => {
                        anyhow::bail!(
                            "prepared graph facts do not cover the required TS fact plan"
                        );
                    }
                    SuppliedFactPolicy::RequireComplete | SuppliedFactPolicy::ScopedExports if !missing.is_empty() => {
                        return Err(missing_prepared_graph_facts(&missing));
                    }
                    SuppliedFactPolicy::RequireComplete | SuppliedFactPolicy::ScopedExports if universe_mismatch => {
                        anyhow::bail!(
                            "prepared graph fact universe does not match the requested graph files"
                        );
                    }
                    SuppliedFactPolicy::RequireComplete | SuppliedFactPolicy::ScopedExports => None,
                    SuppliedFactPolicy::FillSparse => {
                        let fallback_paths = if !covers_plan || universe_mismatch {
                            graph_files.indexable().to_vec()
                        } else {
                            missing
                        };
                        (!fallback_paths.is_empty() || universe_mismatch).then(|| {
                            collect_ts_facts_with_session_and_context(
                                &session,
                                &fallback_paths,
                                fact_plan,
                                &fact_context(),
                            )
                        })
                    }
                }
            }
            None => None,
        };
        let fallback_lookup = facts
            .zip(fallback_facts.as_ref())
            .map(|(primary, fallback)| {
                FallbackTsFactLookup::new(
                    primary,
                    fallback,
                    !primary.covers_ts_fact_plan(fact_plan),
                    graph_files.all(),
                    graph_files,
                )
            });
        let facts: Option<&dyn TsFactLookup> = fallback_lookup
            .as_ref()
            .map(|lookup| lookup as &dyn TsFactLookup)
            .or(facts)
            .or_else(|| owned_facts.as_ref().map(|facts| facts as &dyn TsFactLookup));
        if plan.requires_complete_flow(fact_plan) {
            require_complete_value_flow(graph_files.indexable(), facts)?;
        }
        let mut edge_state = builder_core_components::EdgeBuildState::default();
        let edge_sources = graph_edge_sources(&session, &edge_inputs);
        let needs_workspace = plan.imports || plan.resources || plan.workspace || plan.package
            || plan.assets || plan.symbols || plan.symbol_import_selectors
            || plan.barrel_reexport_selectors || plan.calls || plan.extends
            || (plan.generated_sources && config_options.is_some_and(|o| !o.generated_sources.is_empty()));
        let owned_workspace = (needs_workspace && edge_inputs.workspace.is_none()).then(|| {
            load_indexed_from_files(root, graph_files.all()).unwrap_or_default()
        });
        let empty_workspace = crate::codebase::workspace_resolution::IndexedWorkspaceMap::default();
        let workspace = edge_inputs.workspace.or(owned_workspace.as_ref()).unwrap_or(&empty_workspace);
        let owned_playwright_snapshot = (edge_inputs.visible_paths.is_none() && (plan.playwright_routes || plan.playwright_integration_routes || plan.playwright_selectors))
            .then(|| crate::codebase::ts_source::VisiblePathSnapshot::from_paths(root, graph_files.all()));
        let playwright_snapshot = edge_inputs.visible_paths.or(owned_playwright_snapshot.as_ref());
        let (extra_components, component_gaps) = builder_core_components::expand_missing_components(
            graph_files, facts, &resolver, workspace, &session, (fact_plan, &fact_context(), &edge_sources),
            playwright_snapshot.filter(|_| plan.playwright_routes || plan.playwright_integration_routes).map(|s| (root, s)),
        );
        let component_lookup = facts.zip(extra_components.as_ref()).map(|(primary, extra)| {
            FallbackTsFactLookup::new(primary, extra, true, graph_files.all(), graph_files)
        });
        let facts: Option<&dyn TsFactLookup> = component_lookup
            .as_ref()
            .map(|lookup| lookup as &dyn TsFactLookup)
            .or(facts);
        let projected = facts.and_then(|lookup| {
            builder_core_components::project_local_facts(&edge_inputs, fact_plan, lookup, &resolver, &edge_sources)
        });
        let shell_lookup = facts.zip(projected.as_ref()).map(|(primary, extra)| {
            FallbackTsFactLookup::new(primary, extra, true, graph_files.all(), graph_files)
        });
        let facts = shell_lookup.as_ref().map(|lookup| lookup as &dyn TsFactLookup).or(facts);
        let sources = graph_files.import_sources(facts);
        let files = sources.as_ref();
        for file in files {
            edge_state.forward.entry(NodeId::file_in(&edge_inputs.interner, file)).or_default();
        }
        let parsed_imports = parsed_imports_for_plan(plan, config_options, files, facts)?;
        crate::invocation::check_timeout()?;
        let mut fact_diagnostics = graph_fact_diagnostics(fact_plan, files, facts, root, graph_files, &resolver);
        for (path, gap) in component_gaps {
            fact_diagnostics.component_resource_gaps.entry(path).or_insert(gap);
        }
        builder_core_components::record_missing_angular_resources(
            graph_files,
            &parsed_imports,
            &mut fact_diagnostics,
        );
        record_language_symbols(&edge_inputs, &session, &mut fact_diagnostics);
        record_rust_name_gaps(&edge_inputs, &session, &mut fact_diagnostics);
        let (owned_dotnet, owned_swift) = prepare_native_graph_facts(&session, &edge_inputs, &edge_sources);
        let edge_inputs = GraphEdgeBuildInputs {
            route_projection: edge_inputs.route_projection.clone(),
            dotnet_facts: owned_dotnet.as_deref().or(edge_inputs.dotnet_facts),
            swift_facts: owned_swift.as_deref().or(edge_inputs.swift_facts),
            interner: edge_inputs.interner.clone(),
            ..edge_inputs
        };
        let (import_targets, mut edge_roles, dotnet_diagnostics) = collect_and_merge_all_edges(
            &edge_inputs,
            playwright_snapshot,
            facts,
            EdgeResolutionContext {
                resolver: &resolver,
                session: &session,
                sources: &edge_sources,
            },
            &parsed_imports,
            workspace,
            (edge_state.as_maps(), &mut fact_diagnostics),
        )?;
        if plan.imports {
            builder_core_components::add_script_edges(
                &fact_diagnostics, &mut edge_state.forward, &mut edge_roles,
            );
        }
        let class_ancestry = if plan.extends || plan.calls {
            class_ancestry_for_graph(
                &edge_inputs,
                facts.expect("class/call facts prepared"),
                &resolver,
                &session,
                &edge_state.resolved_call_sites,
                workspace,
            )
        } else {
            Default::default()
        };
        if plan.extends {
            edge_state
                .class_declarations
                .extend(class_ancestry.classes.iter().cloned());
            for ((path, id), target) in &class_ancestry.targets {
                if let Some(class) = edge_state
                    .class_declarations
                    .iter()
                    .find(|class| &class.file == path && class.callable_id == *id)
                {
                    let extends = vec![(class.node(), target.clone(), EdgeKind::Extends)];
                    merge_edges(&mut edge_state.forward, extends);
                }
            }
        }
        include!("finish.rs")
}
