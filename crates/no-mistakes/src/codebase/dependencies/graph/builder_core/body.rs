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
        let mut supplemental_references = fx_set();
        let mut forward: EdgeMap = EdgeMap::default();
        let (mut selector_import_sites, mut resource_edge_details, mut resource_diagnostics) = (SelectorImportSites::default(), fx_map(), Vec::new());
        let (mut playwright_navigations, mut module_files, mut callable_export_resolutions) = (Default::default(), fx_map(), fx_map());
        let (mut resolved_call_sites, mut assertion_call_sites) = (Vec::new(), AssertionCallSites::default());
        let mut opaque_external_members = fx_map();
        let (mut call_prerequisites, mut call_execution) = (CallPrerequisites::default(), fx_map());
        let mut class_declarations = Vec::new();
        let edge_sources = graph_edge_sources(&session, &edge_inputs);
        let extra_components = facts.filter(|_| fact_plan.needs_import_facts() || fact_plan.symbols).map(|lookup| crate::codebase::ts_source::facts::collect::components::expand_missing_with_resolver(graph_files.indexable(), lookup, &resolver, &session, fact_plan, &fact_context(), &edge_sources)).filter(|extra| !extra.is_empty());
        let component_lookup = facts.zip(extra_components.as_ref()).map(|(primary, extra)| FallbackTsFactLookup::new(primary, extra, false, graph_files.all(), graph_files));
        let facts: Option<&dyn TsFactLookup> = component_lookup.as_ref().map(|l| l as &dyn TsFactLookup).or(facts);
        let sources = graph_files.import_sources(facts);
        let files = sources.as_ref();
        for file in files {
            forward
                .entry(NodeId::file_in(&edge_inputs.interner, file))
                .or_default();
        }
        let parsed_imports = parsed_imports_for_plan(plan, files, facts)?;
        crate::invocation::check_timeout()?;
        let needs_workspace = plan.imports
            || plan.resources
            || plan.workspace
            || plan.package
            || plan.symbols
            || plan.symbol_import_selectors
            || plan.barrel_reexport_selectors
            || plan.calls
            || plan.extends;
        let owned_workspace = (needs_workspace && edge_inputs.workspace.is_none()).then(|| {
            load_indexed_from_files(root, graph_files.all()).unwrap_or_default()
        });
        let empty_workspace = crate::codebase::workspace_resolution::IndexedWorkspaceMap::default();
        let workspace = edge_inputs.workspace
            .or(owned_workspace.as_ref())
            .unwrap_or(&empty_workspace);
        let mut fact_diagnostics = graph_fact_diagnostics(fact_plan, files, facts);
        record_language_symbols(&edge_inputs, &session, &mut fact_diagnostics);
        record_rust_name_gaps(&edge_inputs, &session, &mut fact_diagnostics);
        let owned_playwright_snapshot = (edge_inputs.visible_paths.is_none() && (plan.playwright_routes || plan.playwright_integration_routes || plan.playwright_selectors))
            .then(|| crate::codebase::ts_source::VisiblePathSnapshot::from_paths(root, graph_files.all()));
        let playwright_snapshot = edge_inputs.visible_paths.or(owned_playwright_snapshot.as_ref());
        let (owned_dotnet, owned_swift) = prepare_native_graph_facts(&session, &edge_inputs, &edge_sources);
        let edge_inputs = GraphEdgeBuildInputs {
            route_projection: edge_inputs.route_projection.clone(),
            dotnet_facts: owned_dotnet.as_deref().or(edge_inputs.dotnet_facts),
            swift_facts: owned_swift.as_deref().or(edge_inputs.swift_facts),
            interner: edge_inputs.interner.clone(),
            ..edge_inputs
        };
        let (import_targets, dotnet_diagnostics) = collect_and_merge_all_edges(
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
            EdgeMaps {
                supplemental_references: &mut supplemental_references,
                forward: &mut forward,
                resource_edge_details: &mut resource_edge_details,
                selector_import_sites: &mut selector_import_sites,
                resource_diagnostics: &mut resource_diagnostics,
                playwright_navigations: &mut playwright_navigations,
                callable_export_resolutions: &mut callable_export_resolutions,
                module_files: &mut module_files,
                resolved_call_sites: &mut resolved_call_sites,
                assertion_call_sites: &mut assertion_call_sites,
                call_execution: &mut call_execution,
                opaque_external_members: &mut opaque_external_members,
                call_prerequisites: &mut call_prerequisites,
                class_declarations: &mut class_declarations,
            },
        )?;
        let class_ancestry = if plan.extends || plan.calls {
            class_ancestry_for_graph(
                &edge_inputs,
                facts.expect("class/call facts prepared"),
                &resolver,
                &session,
                &resolved_call_sites,
                workspace,
            )
        } else {
            Default::default()
        };
        if plan.extends {
            class_declarations.extend(class_ancestry.classes.iter().cloned());
            for ((path, id), target) in &class_ancestry.targets {
                if let Some(class) = class_declarations
                    .iter()
                    .find(|class| &class.file == path && class.callable_id == *id)
                {
                    let extends = vec![(class.node(), target.clone(), EdgeKind::Extends)];
                    merge_edges(&mut forward, extends);
                }
            }
        }
        include!("finish.rs")
}
