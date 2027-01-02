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
    /// Collect Swift identities independently of Rust and C#.
    pub swift_calls: bool,
    /// Traversal scope for `native_calls` (`None` defaults to `Direct`).
    pub native_call_traversal: Option<CallTraversal>,
    /// Opt-in callable ReactRender edges for navigation checks.
    pub jsx_renders: bool,
    /// Retain root-local module-mock projections for call policies.
    #[doc(hidden)]
    pub mock_boundaries: bool,
    /// Collect proven full hoisted Vitest mock boundaries for test planning.
    #[doc(hidden)]
    pub vitest_mock_boundaries: bool,
    /// Explicit assertion ownership contracts, excluded from default graphs.
    pub assertion_owners: bool,
    /// Built-in receiver proofs. Excluded from `all()` and from assertion ownership.
    pub builtin_receivers: bool,
    /// Retain import-selector mappings for effects consumers of call records.
    pub effect_selectors: bool,
    /// Resolve configured call targets through alternate module export spellings.
    #[doc(hidden)]
    pub call_module_lookup: bool,
    /// Retain used export origins and, with calls, exact value-import selectors.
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
    /// Structured traversals distinguish compiler-only edges from runtime loads.
    pub import_roles: bool,
    pub jsdoc_imports: bool,
    /// Test planning follows injected loaders, including in late component imports.
    pub injected_require: bool,
    pub route_imports: bool,
    pub workspace: bool,
    /// Emitted JS output -> TS/JS source links when tsconfig names rootDir and outDir.
    pub emitted_outputs: bool,
    /// Keep shadowed package entries for test selection.
    pub runtime_workspace_entries: bool,
    pub package: bool,
    pub tests: bool,
    pub markdown: bool,
    pub ci: bool,
    /// Build canonical GitHub Actions workflow topology edges.
    pub workflow_topology: bool,
    /// Allow alternative methods and decoded request segments for test plans.
    pub recall_route_matching: bool,
    pub routes: bool,
    pub queues: bool,
    pub playwright_routes: bool,
    /// Project `routeCoverageSources` edges without Playwright spec discovery.
    pub playwright_integration_routes: bool,
    /// Build `EdgeKind::Selector` edges from playwright analysis.
    pub playwright_selectors: bool,
    pub http: bool,
    pub process: bool,
    pub assets: bool,
    /// File reads, static globs, and module and worker URLs in TS/JS.
    pub resources: bool,
    /// Declared generator output → input edges from `generatedSources`.
    pub generated_sources: bool,
    /// `angular-file-replacement` edges from Angular `fileReplacements`.
    pub angular_replacements: bool,
    /// Retain the Angular workspace so test planning can follow replacements per test target.
    pub angular_workspace: bool,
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
            jsdoc_imports: true,
            // Legacy unfiltered traversal must opt in to RouteImport by name instead
            // of unioning it with ordinary call-pruned imports.
            route_imports: false,
            workspace: true,
            emitted_outputs: true,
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
            generated_sources: true,
            angular_replacements: true,
            angular_workspace: true,
            react: true,
            dotnet: true,
            swift: true,
            terraform: true,
            language_frontends: true,
            ..Self::default()
        }
    }

}
include!("build_plan_allowed.rs");

include!("build_plan_queries.rs");
include!("build_plan_merge.rs");
