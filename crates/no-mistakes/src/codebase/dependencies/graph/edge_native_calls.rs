// Nested calls can share an offset and kind. Include the callee span length.
type NativeUnknowns = FxHashMap<PathBuf, FxHashMap<(u32, crate::codebase::dependencies::extract::InvocationKind, usize), &'static str>>;

/// Outputs collected from native (Rust, C#, Swift) call-identity frontends.
struct NativeCallOutputs<'a> {
    forward: &'a mut EdgeMap,
    callable_nodes: &'a mut Vec<NodeId>,
    resolved_call_sites: &'a mut Vec<ResolvedCallSite>,
    csharp_files: &'a mut FxHashMap<PathBuf, Option<PathBuf>>,
    native_unknowns: &'a mut NativeUnknowns,
    native_syntax_gaps: &'a mut FxHashMap<PathBuf, Vec<NativeSyntaxGap>>,
    parse_errors: &'a mut HashMap<PathBuf, String>,
}

/// Project scoped Rust, C#, and Swift invocation identities and syntax
/// recovery gaps into `DepGraph`. Gated on `GraphBuildPlan::native_calls`
/// or individual language call plans,
/// configured language roots (`rust_packages`, `dotnet_projects`, `swift_packages`, `swift_xcode`),
/// and `GraphBuildPlan::native_call_traversal`.
fn collect_native_call_edges(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    sources: &crate::codebase::ts_source::SourceStore,
    outputs: NativeCallOutputs<'_>,
) {
    let Some(config) = edge_inputs.config_options else {
        return;
    };
    let traversal = edge_inputs
        .plan
        .native_call_traversal
        .unwrap_or(CallTraversal::Direct);
    if (edge_inputs.plan.native_calls || edge_inputs.plan.rust_calls) && !config.rust_packages.is_empty() {
        let rust_out = rust_test_facts::invocations::collect_rust_invocations(
            edge_inputs.root,
            edge_inputs.graph_files.all(),
            &config.rust_packages,
            sources,
            traversal,
            &edge_inputs.interner,
        );
        merge_edges(outputs.forward, rust_out.edges);
        outputs.callable_nodes.extend(rust_out.callable_nodes);
        outputs.resolved_call_sites.extend(rust_out.call_sites);
        outputs.native_syntax_gaps.extend(rust_out.syntax_gaps);
        outputs.parse_errors.extend(rust_out.parse_errors);
    }
    if edge_inputs.plan.needs_csharp_calls() && !config.dotnet_projects.is_empty() {
        let owned = edge_inputs
            .dotnet_facts
            .is_none_or(|f| !f.invocations_collected)
            .then(|| {
                crate::codebase::dotnet::collect_dotnet_facts_with_options(
                    edge_inputs.root,
                    edge_inputs.graph_files.all(),
                    &config.dotnet_projects,
                    Some(sources),
                    true,
                )
            });
        if let Some(facts) = owned.as_ref().or(edge_inputs.dotnet_facts) {
            for (path, file) in &facts.files {
                if !file.invocations.syntax_gaps.is_empty() {
                    outputs
                        .native_syntax_gaps
                        .insert(path.clone(), file.invocations.syntax_gaps.clone());
                }
            }
            for project in &facts.failed_projects {
                outputs.parse_errors.entry(project.clone())
                    .or_insert_with(|| "failed to read configured .NET project".to_string());
            }
            for unread in &facts.unread_files {
                outputs
                    .parse_errors
                    .entry(unread.clone())
                    .or_insert_with(|| "failed to read .NET source file".to_string());
            }
            let csharp_out = crate::codebase::dotnet::csharp_invocations::resolve_dotnet_invocations(
                facts,
                traversal,
                &edge_inputs.interner,
            );
            *outputs.csharp_files = csharp_out.files;
            outputs.native_unknowns.extend(csharp_out.unknowns);
            merge_edges(outputs.forward, csharp_out.edges);
            outputs.callable_nodes.extend(csharp_out.callable_nodes);
            outputs.resolved_call_sites.extend(csharp_out.call_sites);
        }
    }
    if !edge_inputs.plan.needs_swift_calls() {
        return;
    }
    if !config.swift_packages.is_empty() || !config.swift_xcode.is_empty() {
        let owned = edge_inputs
            .swift_facts
            .is_none_or(|f| !f.invocations_collected)
            .then(|| {
                crate::codebase::swift::collect_swift_facts_with_options(
                    edge_inputs.root,
                    edge_inputs.graph_files.all(),
                    &config.swift_packages,
                    config.swift_toolchain_version.as_deref(),
                    &config.swift_xcode,
                    Some(sources),
                    true,
                )
            });
        if let Some(facts) = owned.as_ref().or(edge_inputs.swift_facts) {
            for (path, file) in &facts.files {
                if !file.invocations.syntax_gaps.is_empty() {
                    outputs
                        .native_syntax_gaps
                        .insert(path.clone(), file.invocations.syntax_gaps.clone());
                }
            }
            for unread in &facts.unread_files {
                outputs
                    .parse_errors
                    .entry(unread.clone())
                    .or_insert_with(|| "failed to read Swift source file".to_string());
            }
            for root in &facts.missing_package_roots {
                outputs
                    .parse_errors
                    .entry(no_mistakes_invocation::RepoPath::resolve_os_path(root, "Package.swift"))
                    .or_insert_with(|| {
                        "configured Swift package has no usable Package.swift".to_string()
                    });
            }
            let swift_out = crate::codebase::swift::resolve_swift_invocations(
                facts,
                traversal,
                &edge_inputs.interner,
            );
            merge_edges(outputs.forward, swift_out.edges);
            outputs.callable_nodes.extend(swift_out.callable_nodes);
            outputs.resolved_call_sites.extend(swift_out.call_sites);
        }
    }
}

impl ResolvedCallSite {
    /// Why a Swift occurrence has no safe traversal target.
    pub fn swift_unknown_reason(&self) -> Option<&'static str> {
        if self.file.extension()? != "swift" || self.target != ResolvedCallTarget::Unknown {
            return None;
        }
        Some(if self.source_callee.contains('.') {
            "Swift receiver or member dispatch does not prove a single declaration"
        } else {
            "Swift function, initializer or closure binding does not prove a single declaration"
        })
    }
}

impl DepGraph {
    /// Why the native resolver could not prove a target for this occurrence.
    pub fn native_unknown_reason(&self, site: &ResolvedCallSite) -> Option<&'static str> {
        self.native_unknowns.get(site.file.as_ref())?.get(&(site.offset, site.invocation, site.source_callee.len())).copied()
    }

    /// Syntax recovery ranges recorded by native frontends for `path`, in
    /// deterministic byte-offset order.
    pub fn native_syntax_gaps(&self, path: &Path) -> &[NativeSyntaxGap] {
        let normalized = crate::codebase::ts_resolver::normalize_path(path);
        self.native_syntax_gaps
            .get(&normalized)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Syntax recovery ranges in `path` that can affect a call at `byte_offset`
    /// inside `caller_scope`. Unrelated sibling declaration syntax errors are excluded.
    pub fn relevant_native_syntax_gaps(
        &self,
        path: &Path,
        caller_scope: Option<&str>,
        byte_offset: usize,
    ) -> Vec<&NativeSyntaxGap> {
        self.native_syntax_gaps(path)
            .iter()
            .filter(|gap| gap.is_relevant_to(caller_scope, byte_offset))
            .collect()
    }

    /// All files that recorded at least one native syntax recovery gap.
    pub fn native_syntax_gap_files(&self) -> Vec<&Path> {
        let mut files: Vec<&Path> = self
            .native_syntax_gaps
            .keys()
            .map(PathBuf::as_path)
            .collect();
        files.sort();
        files
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "edge_native_calls_tests/mod.rs"]
mod edge_native_calls_tests;
