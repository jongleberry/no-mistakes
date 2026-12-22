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
    route_callers_by_decl: FxHashMap<&'a str, Vec<(&'a Path, Option<usize>)>>,
}

impl<'a> SwiftReverseIndex<'a> {
    fn build(
        root: &Path,
        facts: &'a crate::codebase::swift::SwiftFactMap,
        all_files: &'a [PathBuf],
        config_options: &GraphConfigOptions,
    ) -> Self {
        let (swiftpm_owner, owning_packages, member_targets) = build_swift_ownership_maps(facts);
        let (allowed_root_sets, file_allowed_roots) =
            build_swift_allowed_roots_map(facts, &owning_packages, &member_targets);
        let (target_members, file_targets, reverse_target_deps) =
            build_swift_target_dep_maps(facts, &swiftpm_owner);
        let reverse_manifest_edges =
            build_swift_manifest_reverse_map(facts, all_files, &swiftpm_owner);
        let (importers_by_target_name, target_names_by_file) = build_swift_import_maps(facts);
        let (referrers_by_decl, decls_by_file) = build_swift_reference_maps(facts);
        let (test_targets_by_file, helper_callers) = build_swift_helper_maps(facts);
        let route_callers_by_decl =
            build_swift_route_reverse_map(root, facts, config_options, &owning_packages);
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
            route_callers_by_decl,
        }
    }

    fn owning_package(&self, path: &Path) -> Option<usize> {
        self.owning_packages
            .get(path)
            .and_then(|owners| owners.first().copied())
    }

    fn allowed_roots_contains(&self, from: &Path, to: &Path) -> bool {
        self.file_allowed_roots
            .get(from)
            .is_some_and(|&idx| self.allowed_root_sets[idx].iter().any(|r| to.starts_with(r)))
    }

    fn target_visible(&self, from: &Path, to: &Path) -> bool {
        let Some(source) = self.facts.files.get(from) else {
            return true;
        };
        let Some(target_file) = self.facts.files.get(to) else {
            return true;
        };
        let Some(target_name) = target_file.target.as_deref() else {
            return true;
        };
        let Some(target_pkg_idx) = self.owning_package(to) else {
            return true;
        };
        let target_pkg = &self.facts.packages[target_pkg_idx];
        let source_pkg = self.owning_package(from).map(|idx| &self.facts.packages[idx]);
        let source_target = source_pkg.and_then(|pkg| pkg.targets.get(source.target.as_ref()?));
        if source_target.is_none()
            || source_pkg.is_some_and(|pkg| pkg.identity_path() != target_pkg.identity_path())
        {
            return !target_pkg
                .targets
                .get(target_name)
                .is_some_and(|meta| meta.is_test);
        }
        source.target.as_deref() == Some(target_name)
            || source_target
                .is_some_and(|meta| meta.dependencies.iter().any(|dep| dep == target_name))
    }
}

type SwiftOwnershipMaps<'a> = (
    FxHashMap<&'a Path, usize>,
    FxHashMap<&'a Path, Vec<usize>>,
    FxHashMap<&'a Path, Vec<(usize, &'a str)>>,
);

fn build_swift_ownership_maps<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
) -> SwiftOwnershipMaps<'a> {
    let mut swiftpm_owner: FxHashMap<&'a Path, usize> = fx_map();
    let mut owning_packages: FxHashMap<&'a Path, Vec<usize>> = fx_map();
    let mut member_targets: FxHashMap<&'a Path, Vec<(usize, &'a str)>> = fx_map();
    for (pkg_idx, package) in facts.packages.iter().enumerate() {
        for target in package.targets.values() {
            for member in &target.members {
                member_targets
                    .entry(member.as_path())
                    .or_default()
                    .push((pkg_idx, target.name.as_str()));
                if package.xcode.is_some() {
                    let owners = owning_packages.entry(member.as_path()).or_default();
                    if !owners.contains(&pkg_idx) {
                        owners.push(pkg_idx);
                    }
                }
            }
        }
    }
    for path in facts.files.keys() {
        if let Some(pkg_idx) = facts
            .packages
            .iter()
            .enumerate()
            .filter(|(_, pkg)| pkg.xcode.is_none() && path.starts_with(&pkg.package_root))
            .max_by_key(|(_, pkg)| pkg.package_root.components().count())
            .map(|(idx, _)| idx)
        {
            swiftpm_owner.insert(path.as_path(), pkg_idx);
            owning_packages.entry(path.as_path()).or_default().push(pkg_idx);
        }
    }
    (swiftpm_owner, owning_packages, member_targets)
}
