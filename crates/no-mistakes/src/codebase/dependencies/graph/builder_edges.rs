/// Collects every configured edge kind and merges each into `forward`.
struct EdgeMaps<'a> {
    supplemental_references: &'a mut FxHashSet<Edge>,
    forward: &'a mut EdgeMap,
    resource_edge_details: &'a mut ResourceEdgeDetails,
    selector_import_sites: &'a mut SelectorImportSites,
    resource_diagnostics: &'a mut Vec<ResourceGraphDiagnostic>,
    playwright_navigations: &'a mut crate::codebase::playwright_hooks::PlaywrightNavigations,
    callable_export_resolutions: &'a mut FxHashMap<(PathBuf, String), ExportedCallableResolution>,
    module_files: &'a mut FxHashMap<String, FxHashSet<PathBuf>>,
    resolved_call_sites: &'a mut Vec<ResolvedCallSite>,
    assertion_call_sites: &'a mut AssertionCallSites,
    call_execution: &'a mut CallExecution,
    opaque_external_members: &'a mut FxHashMap<PathBuf, OpaqueExternalMembers>,
    call_prerequisites: &'a mut CallPrerequisites,
    class_declarations: &'a mut Vec<ClassDeclaration>,
}
struct EdgeResolutionContext<'a> {
    resolver: &'a dyn ImportResolution,
    session: &'a crate::codebase::analysis_session::AnalysisSession,
    sources: &'a Arc<SourceStore>,
}
fn collect_and_merge_all_edges(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    playwright_snapshot: Option<&crate::codebase::ts_source::VisiblePathSnapshot>,
    facts: Option<&dyn TsFactLookup>,
    resolution: EdgeResolutionContext<'_>,
    parsed_imports: &ParsedImports<'_>,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    (maps, diagnostics): (EdgeMaps<'_>, &mut GraphFactDiagnostics),
) -> Result<(ImportTargetMap, EdgeRoles, Vec<crate::codebase::dotnet::DotnetSolutionDiagnostic>)> {
    let EdgeMaps {
        supplemental_references,
        forward,
        resource_edge_details,
        selector_import_sites,
        resource_diagnostics,
        playwright_navigations,
        callable_export_resolutions,
        module_files,
        resolved_call_sites,
        assertion_call_sites,
        call_execution,
        opaque_external_members,
        call_prerequisites,
        class_declarations,
    } = maps;
    require_core_edge_facts(edge_inputs.plan, facts)?;
    crate::invocation::check_timeout()?;
    let mut core = collect_independent_core_edges(
        edge_inputs, facts, resolution.resolver, resolution.session, parsed_imports, workspace,
    );
    selector_import_sites.extend(std::mem::take(&mut core.symbols.1));
    let mut import_targets = std::mem::take(&mut core.import_targets);
    let edge_roles = std::mem::take(&mut core.edge_roles);
    expand_nested_assets(edge_inputs, &resolution, parsed_imports, &mut core, diagnostics);
    merge_independent_core_edges(forward, core);
    merge_barrel_reexport_selectors(
        edge_inputs, facts, resolution.resolver, workspace, &import_targets,
        forward, selector_import_sites,
    );
    // All projections share workspace package resolution with import edges.
    let package_resolver =
        WorkspaceFallbackResolver::new(resolution.resolver, workspace, edge_inputs.graph_files);
    project_standalone_export_reads(edge_inputs, facts, &package_resolver, &mut import_targets);
    if edge_inputs.plan.calls || edge_inputs.plan.extends {
        let pass = collect_call_edges_for_core(
            edge_inputs,
            facts.expect("call plan requires TS facts"),
            &package_resolver,
            callable_export_resolutions,
            module_files,
            &mut import_targets,
        );
        merge_edges(forward, pass.edges);
        merge_edges(forward, pass.assertion_edges);
        debug_assert!(resolved_call_sites.is_empty());
        *resolved_call_sites = pass.sites;
        *assertion_call_sites = pass.assertion_sites;
        *call_execution = pass.call_execution;
        opaque_external_members.extend(pass.opaque_external_members);
        call_prerequisites.extend(pass.call_prerequisites);
        class_declarations.extend(pass.classes);
    }
    let resolver = resolution.resolver;
    let edge_inputs = &GraphEdgeBuildInputs {
        route_projection: edge_inputs.route_projection.clone(),
        playwright_settings: crate::codebase::playwright_hooks::PlaywrightGraphScope {
            imports: Some(crate::codebase::playwright_hooks::GraphImports {
                targets: &import_targets,
                resolver: &package_resolver,
            }),
            integration_routes_only: !edge_inputs.plan.playwright_routes,
            ..edge_inputs.playwright_settings
        },
        interner: edge_inputs.interner.clone(),
        ..*edge_inputs
    };
    let dotnet_diagnostics = collect_remaining_edges(
        edge_inputs,
        playwright_snapshot,
        facts,
        resolution,
        EdgeMaps {
            supplemental_references,
            forward: &mut *forward,
            resource_edge_details,
            selector_import_sites: &mut *selector_import_sites,
            resource_diagnostics,
            playwright_navigations,
            callable_export_resolutions,
            module_files,
            resolved_call_sites,
            assertion_call_sites,
            call_execution,
            opaque_external_members,
            call_prerequisites,
            class_declarations,
        },
    )?;
    merge_http_owner_selectors(edge_inputs, facts, resolver, workspace, forward, selector_import_sites);
    Ok((import_targets, edge_roles, dotnet_diagnostics))
}
fn collect_import_edges_for_core(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    parsed_imports: &ParsedImports<'_>,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
) -> ImportPass {
    if !edge_inputs.plan.imports && !edge_inputs.plan.resources {
        return ImportPass::default();
    }
    let mut pass = collect_import_edges(
        parsed_imports,
        resolver,
        workspace,
        edge_inputs.graph_files,
        edge_inputs.plan,
        &edge_inputs.interner,
    );
    LinkedInputs::append_tsconfig_link_edges(edge_inputs, parsed_imports, &mut pass.edges);
    append_possible_module_urls(edge_inputs, parsed_imports, resolver, workspace, &mut pass);
    if edge_inputs.plan.imports {
        append_glob_edges(edge_inputs, parsed_imports, &mut pass);
    } else {
        // Jest still needs import targets to reach helpers that register manual mocks.
        pass.edges.clear();
    }
    pass
}
fn collect_route_import_edges_for_core(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> Vec<Edge> {
    if !edge_inputs.plan.route_imports {
        return Vec::new();
    }
    collect_route_import_edges(
        edge_inputs.graph_files.indexable(),
        facts.expect("route-import plan requires TS facts"),
        edge_inputs.tsconfig,
        edge_inputs.tsconfig_catalog,
        edge_inputs.graph_files,
        session,
    )
}
fn collect_workspace_edges_for_core(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    parsed_imports: &ParsedImports<'_>,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
) -> (Vec<Edge>, EdgeRoles) {
    if !edge_inputs.plan.workspace {
        return (Vec::new(), fx_map());
    }
    collect_workspace_edges(
        parsed_imports,
        resolver,
        workspace,
        edge_inputs.graph_files,
        edge_inputs.plan,
        &edge_inputs.interner,
    )
}
fn collect_package_edges_for_core(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
) -> Vec<Edge> {
    if !edge_inputs.plan.package {
        return Vec::new();
    }
    (crate::codebase::package_analysis::hooks().manifest_edges)(
        edge_inputs.graph_files.all(),
        workspace,
        edge_inputs.graph_files,
        &edge_inputs.interner,
    )
}
include!("builder_edges_symbols.rs");
