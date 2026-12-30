pub(crate) fn server_contracts_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let (options, root, prepared) = server_setup(SharedOptionsFunction::ServerContracts, options)?;
    let filters = server_contract_filters(&root, &options).map_err(to_napi_error)?;
    let report = analyze_project_with_prepared(&prepared, &filters).map_err(to_napi_error)?;
    report.warn_diagnostics(&[]);
    let contracts =
        no_mistakes::server_routes::analyze_contracts_with_prepared(&prepared, &report, &filters)
            .map_err(to_napi_error)?;
    Ok(no_mistakes::cli::json_string(&contracts))
}

/// `files` and `roots` limit the client files of a contract report.
pub(crate) fn server_contract_filters(
    root: &Path,
    options: &ProjectOptions,
) -> anyhow::Result<Vec<String>> {
    let roots = project_roots(options);
    let mut filters = options.filters.clone();
    filters.extend(no_mistakes::cli::checked_root_relative_spellings(
        root, &roots,
    )?);
    Ok(filters)
}

pub(crate) fn flow_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let options = parse_options_value::<super::options::FlowOptions>(options)?;
    let format = options.format;
    let options = build_flow_options(options).map_err(to_napi_error)?;
    let report = no_mistakes::flow_query::run(&options).map_err(to_napi_error)?;
    match format {
        super::options::JsonOutputFormat::Json => Ok(no_mistakes::cli::json_string(&report)),
        super::options::JsonOutputFormat::CompactJson => {
            no_mistakes::cli::to_compact_json_string(&report)
                .map_err(|err| to_napi_error(err.into()))
        }
    }
}

pub(crate) fn build_flow_options(
    options: super::options::FlowOptions,
) -> anyhow::Result<no_mistakes::flow_query::FlowOptions> {
    let target = options
        .target
        .ok_or_else(|| anyhow::anyhow!("target is required for flow"))?;
    let root = resolve_project_root(options.root.as_deref())?;
    let relationships = options
        .relationships
        .iter()
        .map(|relationship| super::options::parse_relationship(relationship))
        .collect::<anyhow::Result<Vec<_>>>()?;
    let direction = match options.direction.as_deref().unwrap_or("both") {
        "deps" => no_mistakes::flow_query::FlowDirection::Deps,
        "dependents" => no_mistakes::flow_query::FlowDirection::Dependents,
        "both" => no_mistakes::flow_query::FlowDirection::Both,
        value => anyhow::bail!("unknown flow direction: {value}"),
    };
    Ok(no_mistakes::flow_query::FlowOptions {
        target,
        root,
        tsconfig: options.tsconfig.map(PathBuf::from),
        config: options.config.map(PathBuf::from),
        direction,
        depth: options.depth.unwrap_or(2),
        relationships,
    })
}
