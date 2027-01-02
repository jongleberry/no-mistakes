impl GraphBuildPlan {
    pub fn from_allowed(allowed: Option<&HashSet<EdgeKind>>) -> Self {
        let Some(allowed) = allowed else {
            return Self::all();
        };
        Self {
            import_roles: false,
            assertion_owners: allowed.contains(&EdgeKind::AssertionOwner),
            builtin_receivers: false,
            calls: allowed.contains(&EdgeKind::Call) || allowed.contains(&EdgeKind::AssertionOwner),
            native_calls: false,
            rust_calls: false,
            csharp_calls: false,
            swift_calls: false,
            native_call_traversal: None,
            jsx_renders: false,
            mock_boundaries: false,
            vitest_mock_boundaries: false,
            effect_selectors: false,
            call_module_lookup: false,
            value_import_selectors: false,
            identifier_provenance: false,
            scoped_transaction_handles: false,
            held_client_facts: false,
            extends: allowed.contains(&EdgeKind::Extends),
            // Resolved call and extends edges use the prepared import projection
            // to find direct and re-exported callable targets. Traversal still
            // emits only the selected relationship's edges.
            imports: allowed.contains(&EdgeKind::Call)
                || allowed.contains(&EdgeKind::AngularFileReplacement)
                || allowed.contains(&EdgeKind::Extends)
                || allowed.contains(&EdgeKind::Import)
                || allowed.contains(&EdgeKind::TypeImport)
                || allowed.contains(&EdgeKind::DynamicImport)
                || allowed.contains(&EdgeKind::ConditionalDynamicImport)
                || allowed.contains(&EdgeKind::Require)
                || allowed.contains(&EdgeKind::ConditionalRequire)
                || allowed.contains(&EdgeKind::RequireResolve),
            route_imports: allowed.contains(&EdgeKind::RouteImport),
            jsdoc_imports: allowed.contains(&EdgeKind::TypeImport)
                || allowed.contains(&EdgeKind::WorkspaceTypeImport),
            workspace: allowed.contains(&EdgeKind::WorkspaceImport)
                || allowed.contains(&EdgeKind::WorkspaceTypeImport),
            emitted_outputs: allowed.contains(&EdgeKind::EmittedOutput),
            package: allowed.contains(&EdgeKind::PackageDependency),
            tests: allowed.contains(&EdgeKind::TestOf)
                || allowed.iter().any(|kind| {
                    matches!(
                        kind,
                        EdgeKind::VitestSetup(_) | EdgeKind::PlaywrightProjectDependency
                    )
                }),
            markdown: allowed.contains(&EdgeKind::MarkdownLink),
            ci: allowed.contains(&EdgeKind::CiInvocation),
            workflow_topology: allowed.contains(&EdgeKind::WorkflowJob)
                || allowed.contains(&EdgeKind::WorkflowStep)
                || allowed.contains(&EdgeKind::WorkflowNeeds)
                || allowed.contains(&EdgeKind::WorkflowUses)
                || allowed.contains(&EdgeKind::WorkflowRun)
                || allowed.contains(&EdgeKind::WorkflowArtifact),
            recall_route_matching: false,
            routes: allowed.contains(&EdgeKind::RouteRef),
            queues: allowed.contains(&EdgeKind::QueueEnqueue)
                || allowed.contains(&EdgeKind::QueueWorker),
            playwright_routes: allowed.contains(&EdgeKind::RouteTest)
                || allowed.contains(&EdgeKind::Layout),
            playwright_integration_routes: false,
            playwright_selectors: allowed.contains(&EdgeKind::Selector),
            http: allowed.contains(&EdgeKind::HttpCall),
            process: allowed.contains(&EdgeKind::ProcessSpawn),
            assets: allowed.contains(&EdgeKind::AssetImport)
                || allowed.contains(&EdgeKind::AngularFileReplacement),
            resources: allowed.contains(&EdgeKind::Resource),
            generated_sources: allowed.contains(&EdgeKind::GeneratedSource),
            angular_replacements: allowed.contains(&EdgeKind::AngularFileReplacement),
            angular_workspace: allowed.contains(&EdgeKind::AngularFileReplacement),
            react: allowed.contains(&EdgeKind::ReactRender),
            symbols: false,
            never_reexports: false,
            component_spreads: false,
            symbol_import_selectors: false,
            barrel_reexport_selectors: false,
            vitest_barrel_runtime: false,
            injected_require: false,
            runtime_workspace_entries: false,
            dotnet: [
                EdgeKind::DotnetUsing,
                EdgeKind::DotnetReference,
                EdgeKind::DotnetProjectDependency,
                EdgeKind::RouteRef,
                EdgeKind::HttpCall,
            ]
            .iter()
            .any(|k| allowed.contains(k)),
            swift: [
                EdgeKind::SwiftImport,
                EdgeKind::SwiftReference,
                EdgeKind::SwiftPackageDependency,
                EdgeKind::RouteRef,
                EdgeKind::HttpCall,
            ]
            .iter()
            .any(|k| allowed.contains(k)),
            terraform: allowed.contains(&EdgeKind::TerraformReference)
                || allowed.contains(&EdgeKind::TerraformModuleRef)
                || allowed.contains(&EdgeKind::TerraformOutputRef),
            language_frontends: allowed_requests_language_frontends(allowed),
            rust_test_facts: false,
            rust_test_plan: false,
            rust_impact: false,
            correspondence_frontends: false,
            trpc: allowed.contains(&EdgeKind::TrpcCall)
                || allowed.contains(&EdgeKind::TrpcProcedure),
        }
    }
}
