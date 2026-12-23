struct SwiftReverseIndex<'a> {
    facts: &'a crate::codebase::swift::SwiftFactMap,
    owning_packages: FxHashMap<&'a Path, Vec<usize>>,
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
    test_targets_by_file: FxHashMap<&'a Path, Vec<usize>>,
    helper_callers: FxHashMap<(usize, &'a str), Vec<&'a Path>>,
    route_callers_by_file: FxHashMap<&'a Path, Vec<&'a Path>>,
}

impl<'a> SwiftReverseIndex<'a> {
    fn build(
        root: &Path,
        facts: &'a crate::codebase::swift::SwiftFactMap,
        all_files: &'a [PathBuf],
        config_options: &GraphConfigOptions,
    ) -> Self {
        let owning_packages = build_swift_ownership_maps(facts);
        let (allowed_root_sets, file_allowed_roots) =
            build_swift_allowed_roots_map(facts, &owning_packages);
        let (target_members, file_targets, reverse_target_deps) =
            build_swift_target_dep_maps(facts);
        let reverse_manifest_edges = build_swift_manifest_reverse_map(facts, all_files);
        let (importers_by_target_name, target_names_by_file) = build_swift_import_maps(facts);
        let (referrers_by_decl, decls_by_file) = build_swift_reference_maps(facts);
        let (test_targets_by_file, helper_callers) = build_swift_helper_maps(facts);
        let route_callers_by_file = build_swift_route_reverse_map(root, facts, config_options);
        Self {
            facts,
            owning_packages,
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
            test_targets_by_file,
            helper_callers,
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

fn build_swift_ownership_maps<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
) -> FxHashMap<&'a Path, Vec<usize>> {
    // Ownership comes straight from the full builder's `swift_owning_packages`
    // (edge_swift_collect_packages.rs); this map only interns the per-file
    // answers as package indices for the reverse index.
    let index_by_identity: FxHashMap<&'a Path, usize> = facts
        .packages
        .iter()
        .enumerate()
        .map(|(idx, package)| (package.identity_path(), idx))
        .collect();
    let mut owning_packages: FxHashMap<&'a Path, Vec<usize>> = fx_map();
    let mut paths: Vec<&'a Path> = facts.files.keys().map(PathBuf::as_path).collect();
    for package in &facts.packages {
        if package.xcode.is_some() {
            paths.extend(
                package
                    .targets
                    .values()
                    .flat_map(|target| target.members.iter())
                    .map(PathBuf::as_path),
            );
        }
    }
    paths.sort();
    paths.dedup();
    for path in paths {
        for owner in swift_owning_packages(facts, path) {
            if let Some(&idx) = index_by_identity.get(owner.identity_path()) {
                let owners = owning_packages.entry(path).or_default();
                if !owners.contains(&idx) {
                    owners.push(idx);
                }
            }
        }
    }
    owning_packages
}
