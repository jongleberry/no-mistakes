impl GraphBuildPlan {
    fn needs_native_calls(self) -> bool {
        self.needs_swift_calls() || self.rust_calls || self.csharp_calls
    }

    #[doc(hidden)]
    pub fn needs_swift_calls(self) -> bool {
        self.native_calls || self.swift_calls
    }

    fn needs_csharp_calls(self) -> bool {
        self.native_calls || self.csharp_calls
    }

    pub(crate) fn needs_dotnet_facts(self) -> bool {
        self.dotnet || self.http || self.routes || self.needs_csharp_calls()
    }

    pub(crate) fn needs_swift_facts(self) -> bool {
        self.swift || self.http || self.routes || self.needs_swift_calls()
    }
}

fn prepare_native_graph_facts(
    session: &crate::codebase::analysis_session::AnalysisSession,
    inputs: &GraphEdgeBuildInputs<'_>,
    sources: &Arc<SourceStore>,
) -> (
    Option<Arc<crate::codebase::dotnet::DotnetFactMap>>,
    Option<Arc<crate::codebase::swift::SwiftFactMap>>,
) {
    let Some(config) = inputs.config_options else {
        return (None, None);
    };
    let p = inputs.plan;
    let need_dotnet = p.needs_dotnet_facts()
        && !config.dotnet_projects.is_empty()
        && !inputs
            .dotnet_facts
            .is_some_and(|f| !p.needs_csharp_calls() || f.invocations_collected);
    let need_swift = p.needs_swift_facts()
        && (!config.swift_packages.is_empty() || !config.swift_xcode.is_empty())
        && !inputs
            .swift_facts
            .is_some_and(|f| !p.needs_swift_calls() || f.invocations_collected);
    if !need_dotnet && !need_swift {
        return (None, None);
    }
    let files = inputs.graph_files.all_shared();
    let dotnet = need_dotnet.then(|| {
        session.dotnet_facts_with_options(
            inputs.root,
            &files,
            &config.dotnet_projects,
            sources,
            p.needs_csharp_calls(),
        )
    });
    let swift = need_swift.then(|| {
        session.swift_facts_with_options(
            inputs.root,
            &files,
            &config.swift_packages,
            config.swift_toolchain_version.as_deref(),
            &config.swift_xcode,
            sources,
            p.needs_swift_calls(),
        )
    });
    (dotnet, swift)
}

fn prepare_dotnet_http_facts(
    inputs: &GraphEdgeBuildInputs<'_>,
    sources: &SourceStore,
) -> Option<crate::codebase::dotnet::DotnetFactMap> {
    let config = inputs.config_options?;
    let needed = inputs.plan.needs_dotnet_facts();
    let satisfied = inputs
        .dotnet_facts
        .is_some_and(|facts| !inputs.plan.needs_csharp_calls() || facts.invocations_collected);
    if !needed || satisfied || config.dotnet_projects.is_empty() {
        return None;
    }
    Some(crate::codebase::dotnet::collect_dotnet_facts_with_options(
        inputs.root,
        inputs.graph_files.all(),
        &config.dotnet_projects,
        Some(sources),
        inputs.plan.needs_csharp_calls(),
    ))
}

fn prepare_swift_http_facts(
    inputs: &GraphEdgeBuildInputs<'_>,
    sources: &SourceStore,
) -> Option<crate::codebase::swift::SwiftFactMap> {
    let config = inputs.config_options?;
    let needed = inputs.plan.needs_swift_facts();
    let satisfied = inputs
        .swift_facts
        .is_some_and(|facts| !inputs.plan.needs_swift_calls() || facts.invocations_collected);
    if !needed || satisfied || (config.swift_packages.is_empty() && config.swift_xcode.is_empty()) {
        return None;
    }
    Some(crate::codebase::swift::collect_swift_facts_with_options(
        inputs.root,
        inputs.graph_files.all(),
        &config.swift_packages,
        config.swift_toolchain_version.as_deref(),
        &config.swift_xcode,
        Some(sources),
        inputs.plan.needs_swift_calls(),
    ))
}
