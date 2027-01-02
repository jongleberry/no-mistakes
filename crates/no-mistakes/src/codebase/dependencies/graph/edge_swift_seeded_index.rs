struct SwiftReverseIndex<'a> {
    scope: SwiftScope<'a>,
    target_members: Vec<Vec<&'a Path>>,
    file_targets: FxHashMap<&'a Path, Vec<usize>>,
    reverse_target_deps: Vec<Vec<usize>>,
    reverse_manifest_edges: FxHashMap<&'a Path, Vec<&'a Path>>,
    importers_by_target_name: FxHashMap<&'a str, Vec<&'a Path>>,
    target_names_by_file: FxHashMap<&'a Path, Vec<&'a str>>,
    referrers_by_decl: FxHashMap<&'a str, Vec<&'a Path>>,
    decls_by_file: FxHashMap<&'a Path, Vec<&'a str>>,
    reverse_helper_edges: FxHashMap<&'a Path, Vec<&'a Path>>,
    reverse_resource_edges: FxHashMap<&'a Path, Vec<&'a Path>>,
    route_callers_by_file: FxHashMap<&'a Path, Vec<&'a Path>>,
}

impl<'a> SwiftReverseIndex<'a> {
    fn build(
        root: &'a Path,
        facts: &'a crate::codebase::swift::SwiftFactMap,
        all_files: &'a [PathBuf],
        config_options: &GraphConfigOptions,
        resource_candidates: Option<&'a [PathBuf]>,
    ) -> Self {
        let (target_members, file_targets, reverse_target_deps) =
            build_swift_target_dep_maps(facts);
        let reverse_manifest_edges = build_swift_manifest_reverse_map(facts, all_files);
        let (importers_by_target_name, target_names_by_file) = build_swift_import_maps(facts);
        let (referrers_by_decl, decls_by_file) = build_swift_reference_maps(facts);
        let reverse_helper_edges = build_swift_helper_reverse_map(facts);
        let reverse_resource_edges = resource_candidates
            .map(|candidates| build_swift_resource_reverse_map(root, facts, candidates))
            .unwrap_or_default();
        let route_callers_by_file = build_swift_route_reverse_map(root, facts, config_options);
        Self {
            scope: SwiftScope::new(facts),
            target_members,
            file_targets,
            reverse_target_deps,
            reverse_manifest_edges,
            importers_by_target_name,
            target_names_by_file,
            referrers_by_decl,
            decls_by_file,
            reverse_helper_edges,
            reverse_resource_edges,
            route_callers_by_file,
        }
    }
}
