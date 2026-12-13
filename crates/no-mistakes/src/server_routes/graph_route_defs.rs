/// Project graph route definitions are projected from the invocation's
/// prepared server facts. They intentionally never fall back to raw parsing.
pub fn route_defs_from_prepared_facts_with_catalog(
    root: &Path,
    tsconfig: &TsConfig,
    tsconfig_catalog: Option<&TsConfigCatalog>,
    route_files: &[PathBuf],
    prepared: &dyn crate::codebase::dependencies::graph::TsFactLookup,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> Vec<(PathBuf, String)> {
    let root = root.canonicalize().unwrap_or(root.to_path_buf());
    let mut definitions = routes_from_prepared_facts_with_catalog(
        &root,
        tsconfig,
        tsconfig_catalog,
        route_files,
        prepared,
        session,
    )
    .into_iter()
    .flat_map(|route| {
        let file = crate::config::resolve(&root, Path::new(&route.file));
        route
            .client_matching_patterns()
            .map(|pattern| (file.clone(), pattern.into_owned()))
            .collect::<Vec<_>>()
    })
    .collect::<Vec<_>>();
    definitions.sort();
    definitions.dedup();
    definitions
}

pub(crate) fn routes_from_prepared_facts_with_catalog(
    root: &Path,
    tsconfig: &TsConfig,
    tsconfig_catalog: Option<&TsConfigCatalog>,
    route_files: &[PathBuf],
    prepared: &dyn crate::codebase::dependencies::graph::TsFactLookup,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> Vec<ServerRoute> {
    let root = root.canonicalize().unwrap_or(root.to_path_buf());
    let facts = route_files
        .iter()
        .filter_map(|path| {
            prepared
                .get_ts_facts(path)
                .and_then(|facts| facts.server_routes.as_ref())
                .cloned()
                .map(|facts| (path.clone(), facts))
        })
        .collect::<HashMap<_, _>>();
    let visible = facts.keys().cloned().collect::<crate::fx::PathSet>();
    if let Some(catalog) = tsconfig_catalog {
        let resolver = ScopedImportResolver::new_in_session(catalog, &visible, session);
        return build_report_with_resolver(&root, &facts, None, &resolver).routes;
    }
    let resolver = ImportResolver::new_in_session(tsconfig, Some(&visible), session);
    build_report_with_resolver(&root, &facts, None, &resolver).routes
}
