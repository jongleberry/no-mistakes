/// Selects which edge producers run while building a dependency graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct GraphBuildPlan {
    /// Opt-in lexical call edges, excluded from `all()`.
    pub calls: bool,
    /// Opt-in native (Rust, C#, Swift) invocation identities and callable edges.
    pub native_calls: bool,
    /// Collect Rust identities without activating Swift or .NET analysis.
    pub rust_calls: bool,
    /// Collect C# identities independently of Rust and Swift.
    pub csharp_calls: bool,
    /// Traversal scope for `native_calls` (`None` defaults to `Direct`).
    pub native_call_traversal: Option<CallTraversal>,
    /// Opt-in callable ReactRender edges for navigation checks.
    pub jsx_renders: bool,
    /// Retain root-local module-mock projections for call policies.
    #[doc(hidden)]
    pub mock_boundaries: bool,
    /// Explicit assertion ownership contracts, excluded from default graphs.
    pub assertion_owners: bool,
    /// Built-in receiver proofs. Excluded from `all()` and from assertion ownership.
    pub builtin_receivers: bool,
    /// Retain import-selector mappings for effects consumers of call records.
    pub effect_selectors: bool,
    /// Resolve configured call targets through alternate module export spellings.
    #[doc(hidden)]
    pub call_module_lookup: bool,
    /// Retain exact runtime value-import selectors during call graph builds.
    #[doc(hidden)]
    pub value_import_selectors: bool,
    /// Retain scalar provenance for configured SQL identifier analysis.
    #[doc(hidden)]
    pub identifier_provenance: bool,
    #[doc(hidden)]
    pub scoped_transaction_handles: bool,
    #[doc(hidden)]
    pub held_client_facts: bool,
    /// Build opt-in class `extends` edges and class declaration records.
    /// Runs the call resolution pass but keeps its `Call` edges and call sites
    /// out unless `calls` is also set. Excluded from `all()`.
    pub extends: bool,
    pub imports: bool,
    pub route_imports: bool,
    pub workspace: bool,
    pub package: bool,
    pub tests: bool,
    pub markdown: bool,
    pub ci: bool,
    /// Build canonical GitHub Actions workflow topology edges.
    pub workflow_topology: bool,
    pub routes: bool,
    pub queues: bool,
    pub playwright_routes: bool,
    /// Build `EdgeKind::Selector` edges from playwright analysis.
    pub playwright_selectors: bool,
    pub http: bool,
    pub process: bool,
    pub assets: bool,
    /// File reads, static globs, and module and worker URLs in TS/JS.
    pub resources: bool,
    pub react: bool,
    pub symbols: bool,
    #[doc(hidden)]
    pub never_reexports: bool,
    #[doc(hidden)]
    pub component_spreads: bool,
    /// Opt-in syntactic symbol consumers and re-export relays.
    pub symbol_import_selectors: bool,
    /// Opt-in export-level selectors restricted to pure re-export barrel modules.
    pub barrel_reexport_selectors: bool,
    /// Preserve execution dependencies when narrowing Vitest barrel imports.
    pub vitest_barrel_runtime: bool,
    pub dotnet: bool,
    pub swift: bool,
    pub terraform: bool,
    pub language_frontends: bool,
    #[doc(hidden)]
    pub rust_test_facts: bool,
    #[doc(hidden)]
    pub rust_test_plan: bool,
    /// Collect Cargo planning facts alongside ordinary Rust impact edges.
    pub rust_impact: bool,
    pub correspondence_frontends: bool,
    /// Opt-in tRPC procedure virtual nodes. Absent from `all()`.
    pub trpc: bool,
}
impl GraphBuildPlan {
    pub fn all() -> Self {
        Self {
            imports: true,
            // Legacy unfiltered traversal must opt in to RouteImport by name instead
            // of unioning it with ordinary call-pruned imports.
            route_imports: false,
            workspace: true,
            package: true,
            tests: true,
            markdown: true,
            ci: true,
            workflow_topology: true,
            routes: true,
            queues: true,
            playwright_routes: true,
            playwright_selectors: true,
            http: true,
            process: true,
            assets: true,
            resources: true,
            react: true,
            dotnet: true,
            swift: true,
            terraform: true,
            language_frontends: true,
            ..Self::default()
        }
    }
    /// Full test-impact graph without conservative route-import reachability.
    /// Playwright selector analysis still uses route-import edges internally,
    /// but generic test impact must retain ordinary call-scope pruning so an
    /// import in a never-called loader does not select unrelated tests.
    pub fn test_impact() -> Self {
        Self {
            route_imports: false,
            ..Self::all()
        }
    }
    pub fn from_allowed(allowed: Option<&HashSet<EdgeKind>>) -> Self {
        let Some(allowed) = allowed else {
            return Self::all();
        };
        Self {
            assertion_owners: allowed.contains(&EdgeKind::AssertionOwner),
            builtin_receivers: false,
            calls: allowed.contains(&EdgeKind::Call) || allowed.contains(&EdgeKind::AssertionOwner),
            native_calls: false, rust_calls: false, csharp_calls: false, native_call_traversal: None,
            jsx_renders: false,
            mock_boundaries: false,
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
                || allowed.contains(&EdgeKind::Extends)
                || allowed.contains(&EdgeKind::Import)
                || allowed.contains(&EdgeKind::TypeImport)
                || allowed.contains(&EdgeKind::DynamicImport)
                || allowed.contains(&EdgeKind::ConditionalDynamicImport)
                || allowed.contains(&EdgeKind::Require)
                || allowed.contains(&EdgeKind::ConditionalRequire)
                || allowed.contains(&EdgeKind::RequireResolve),
            route_imports: allowed.contains(&EdgeKind::RouteImport),
            workspace: allowed.contains(&EdgeKind::WorkspaceImport)
                || allowed.contains(&EdgeKind::WorkspaceTypeImport),
            package: allowed.contains(&EdgeKind::PackageDependency),
            tests: allowed.contains(&EdgeKind::TestOf)
                || allowed.iter().any(|kind| matches!(kind, EdgeKind::VitestSetup(_) | EdgeKind::PlaywrightProjectDependency)),
            markdown: allowed.contains(&EdgeKind::MarkdownLink),
            ci: allowed.contains(&EdgeKind::CiInvocation),
            workflow_topology: allowed.contains(&EdgeKind::WorkflowJob)
                || allowed.contains(&EdgeKind::WorkflowStep)
                || allowed.contains(&EdgeKind::WorkflowNeeds)
                || allowed.contains(&EdgeKind::WorkflowUses)
                || allowed.contains(&EdgeKind::WorkflowRun)
                || allowed.contains(&EdgeKind::WorkflowArtifact),
            routes: allowed.contains(&EdgeKind::RouteRef),
            queues: allowed.contains(&EdgeKind::QueueEnqueue)
                || allowed.contains(&EdgeKind::QueueWorker),
            playwright_routes: allowed.contains(&EdgeKind::RouteTest)
                || allowed.contains(&EdgeKind::Layout),
            playwright_selectors: allowed.contains(&EdgeKind::Selector),
            http: allowed.contains(&EdgeKind::HttpCall),
            process: allowed.contains(&EdgeKind::ProcessSpawn),
            assets: allowed.contains(&EdgeKind::AssetImport),
            resources: allowed.contains(&EdgeKind::Resource),
            react: allowed.contains(&EdgeKind::ReactRender),
            symbols: false,
            never_reexports: false,
            component_spreads: false,
            symbol_import_selectors: false,
            barrel_reexport_selectors: false,
            vitest_barrel_runtime: false,
            dotnet: [EdgeKind::DotnetUsing, EdgeKind::DotnetReference, EdgeKind::DotnetProjectDependency, EdgeKind::RouteRef, EdgeKind::HttpCall].iter().any(|k| allowed.contains(k)),
            swift: [EdgeKind::SwiftImport, EdgeKind::SwiftReference, EdgeKind::SwiftPackageDependency, EdgeKind::RouteRef, EdgeKind::HttpCall].iter().any(|k| allowed.contains(k)),
            terraform: allowed.contains(&EdgeKind::TerraformReference)
                || allowed.contains(&EdgeKind::TerraformModuleRef)
                || allowed.contains(&EdgeKind::TerraformOutputRef),
            language_frontends: allowed_requests_language_frontends(allowed),
            rust_test_facts: false, rust_test_plan: false, rust_impact: false, correspondence_frontends: false,
            trpc: allowed.contains(&EdgeKind::TrpcCall)
                || allowed.contains(&EdgeKind::TrpcProcedure),
        }
    }
}
include!("build_plan_queries.rs");
include!("build_plan_merge.rs");
