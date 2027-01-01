fn collect_dart_http_call_edges(
    root: &Path,
    all_files: &[PathBuf],
    config_options: &GraphConfigOptions,
    route_defs: &[RouteDef],
    sources: &SourceStore,
    interner: &PathInterner,
    recall_route_matching: bool,
) -> Vec<Edge> {
    if config_options.dart_packages.is_empty() {
        return Vec::new();
    }
    let roots =
        crate::codebase::lang_frontends::configured_roots(root, &config_options.dart_packages);
    let dart_files: Vec<PathBuf> = all_files
        .iter()
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("dart"))
        .filter(|path| roots.iter().any(|package_root| path.starts_with(package_root)))
        .cloned()
        .collect();
    if dart_files.is_empty() {
        return Vec::new();
    }
    let prefixes = resolved_backend_prefixes(config_options);
    dart_files
        .par_iter()
        .flat_map(|caller| {
            let Some(source) = crate::codebase::lang_frontends::source_text::read_or_record(
                caller,
                crate::codebase::lang_frontends::source_text::SourceLanguage::Dart,
                sources,
            ) else {
                return Vec::new();
            };
            let calls: Vec<_> = crate::codebase::lang_frontends::extract_http_call_facts(&source)
                .into_iter()
                .filter(|call| prefixes.iter().any(|prefix| call.path.starts_with(prefix)))
                .map(|call| crate::codebase::ts_http_calls::HttpCall {
                    path: call.path,
                    line: call.line as u32,
                    method: (!call.method.is_empty() && call.method != "*").then_some(call.method),
                })
                .collect();
            http_edges_for_calls(caller, &calls, route_defs, interner, recall_route_matching)
        })
        .collect()
}
