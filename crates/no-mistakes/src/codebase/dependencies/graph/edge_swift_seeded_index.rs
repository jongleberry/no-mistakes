struct SwiftReverseIndex<'a> {
    facts: &'a crate::codebase::swift::SwiftFactMap,
    allowed_root_sets: Vec<Vec<PathBuf>>,
    file_allowed_roots: FxHashMap<&'a Path, usize>,
    target_members: Vec<Vec<&'a Path>>,
    file_targets: FxHashMap<&'a Path, Vec<usize>>,
    reverse_target_deps: Vec<Vec<usize>>,
    reverse_manifest_edges: FxHashMap<&'a Path, Vec<&'a Path>>,
    importers_by_target_name: FxHashMap<&'a str, Vec<&'a Path>>,
    target_names_by_file: FxHashMap<&'a Path, Vec<&'a str>>,
    referrers_by_decl: FxHashMap<&'a str, Vec<&'a Path>>,
    decls_by_file: FxHashMap<&'a Path, Vec<&'a str>>,
    reverse_helper_edges: FxHashMap<&'a Path, Vec<&'a Path>>,
    route_callers_by_file: FxHashMap<&'a Path, Vec<&'a Path>>,
}

impl<'a> SwiftReverseIndex<'a> {
    fn build(
        root: &Path,
        facts: &'a crate::codebase::swift::SwiftFactMap,
        all_files: &'a [PathBuf],
        config_options: &GraphConfigOptions,
    ) -> Self {
        let (allowed_root_sets, file_allowed_roots) = build_swift_allowed_roots_map(facts);
        let (target_members, file_targets, reverse_target_deps) =
            build_swift_target_dep_maps(facts);
        let reverse_manifest_edges = build_swift_manifest_reverse_map(facts, all_files);
        let (importers_by_target_name, target_names_by_file) = build_swift_import_maps(facts);
        let (referrers_by_decl, decls_by_file) = build_swift_reference_maps(facts);
        let reverse_helper_edges = build_swift_helper_reverse_map(facts);
        let route_callers_by_file = build_swift_route_reverse_map(root, facts, config_options);
        Self {
            facts,
            allowed_root_sets,
            file_allowed_roots,
            target_members,
            file_targets,
            reverse_target_deps,
            reverse_manifest_edges,
            importers_by_target_name,
            target_names_by_file,
            referrers_by_decl,
            decls_by_file,
            reverse_helper_edges,
            route_callers_by_file,
        }
    }

    fn allowed_roots_contains(&self, from: &Path, to: &Path) -> bool {
        self.file_allowed_roots
            .get(from)
            .is_some_and(|&idx| self.allowed_root_sets[idx].iter().any(|r| to.starts_with(r)))
    }

    fn target_visible(&self, from: &Path, to: &Path) -> bool {
        // Share the full builder's visibility decision (`swift_target_visible`
        // in edge_swift_collect_imports.rs) so the two sides cannot drift.
        match self.facts.files.get(from) {
            Some(source) => swift_target_visible(self.facts, source, to),
            None => true,
        }
    }
}
