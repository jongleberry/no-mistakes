/// Project graph route definitions are projected from the invocation's
/// prepared server facts. They intentionally never fall back to raw parsing.
pub(crate) fn routes_from_prepared_facts_with_catalog(
    root: &Path,
    tsconfig: &TsConfig,
    tsconfig_catalog: Option<&TsConfigCatalog>,
    route_files: &[PathBuf],
    prepared: &dyn crate::codebase::dependencies::graph::TsFactLookup,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> ProjectReport {
    let root = root.canonicalize().unwrap_or(root.to_path_buf());
    let mut facts = route_files
        .iter()
        .filter_map(|path| {
            prepared
                .get_ts_facts(path)
                .and_then(|facts| facts.server_routes.as_deref())
                .cloned()
                .map(|facts| (path.clone(), facts))
        })
        .collect::<HashMap<_, _>>();
    let modules = Some(autoload::Modules { session, paths: prepared.graph_files().unwrap_or(route_files), lookup: prepared });
    let visible = facts.keys().cloned().collect::<crate::fx::PathSet>();
    if let Some(catalog) = tsconfig_catalog {
        let resolver = ScopedImportResolver::new_in_session(catalog, &visible, session);
        return build_report_with_resolver(&root, &mut facts, modules, &resolver);
    }
    let resolver = ImportResolver::new_in_session(tsconfig, Some(&visible), session);
    build_report_with_resolver(&root, &mut facts, modules, &resolver)
}
