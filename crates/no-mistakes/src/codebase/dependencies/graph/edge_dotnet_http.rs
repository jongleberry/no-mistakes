fn prepare_dotnet_http_facts(
    inputs: &GraphEdgeBuildInputs<'_>,
    sources: &SourceStore,
) -> Option<crate::codebase::dotnet::DotnetFactMap> {
    let config = inputs.config_options?;
    if (!inputs.plan.http && !inputs.plan.routes)
        || inputs.dotnet_facts.is_some()
        || config.dotnet_projects.is_empty()
    {
        return None;
    }
    Some(crate::codebase::dotnet::collect_dotnet_facts_with_sources(
        inputs.root,
        inputs.graph_files.all(),
        &config.dotnet_projects,
        Some(sources),
    ))
}

fn prepare_swift_http_facts(
    inputs: &GraphEdgeBuildInputs<'_>,
    sources: &SourceStore,
) -> Option<crate::codebase::swift::SwiftFactMap> {
    let config = inputs.config_options?;
    if (!inputs.plan.http && !inputs.plan.routes)
        || inputs.swift_facts.is_some()
        || (config.swift_packages.is_empty() && config.swift_xcode.is_empty())
    {
        return None;
    }
    Some(crate::codebase::swift::collect_swift_facts_with_config(
        inputs.root,
        inputs.graph_files.all(),
        &config.swift_packages,
        config.swift_toolchain_version.as_deref(),
        &config.swift_xcode,
        Some(sources),
    ))
}
