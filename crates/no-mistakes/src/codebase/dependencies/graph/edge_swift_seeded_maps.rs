type SwiftTargetDepMaps<'a> = (
    Vec<Vec<&'a Path>>,
    FxHashMap<&'a Path, Vec<usize>>,
    Vec<Vec<usize>>,
);

fn build_swift_target_dep_maps<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
) -> SwiftTargetDepMaps<'a> {
    let mut target_id_by_key: FxHashMap<(&'a Path, &'a str), usize> = fx_map();
    let mut target_members: Vec<Vec<&'a Path>> = Vec::new();
    let mut file_targets: FxHashMap<&'a Path, Vec<usize>> = fx_map();
    for package in &facts.packages {
        for target in package.targets.values() {
            let tid = target_members.len();
            target_id_by_key.insert((package.identity_path(), target.name.as_str()), tid);
            // Membership comes straight from the full builder's
            // `swift_target_members` (edge_swift_collect_packages.rs).
            let members: Vec<&'a Path> = swift_target_members(facts, package, target)
                .into_iter()
                .map(PathBuf::as_path)
                .collect();
            for &member in &members {
                file_targets.entry(member).or_default().push(tid);
            }
            target_members.push(members);
        }
    }
    let reverse_target_deps =
        build_swift_reverse_target_deps(facts, &target_members, &target_id_by_key);
    (target_members, file_targets, reverse_target_deps)
}

fn build_swift_reverse_target_deps<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
    target_members: &[Vec<&'a Path>],
    target_id_by_key: &FxHashMap<(&'a Path, &'a str), usize>,
) -> Vec<Vec<usize>> {
    let mut reverse_target_deps: Vec<Vec<usize>> = vec![Vec::new(); target_members.len()];
    let mut tid = 0;
    for package in &facts.packages {
        for target in package.targets.values() {
            let src_tid = tid;
            tid += 1;
            if target_members[src_tid].is_empty() {
                continue;
            }
            for dependency in &target.dependencies {
                for (key, names) in swift_dependency_targets(facts, package, target, dependency) {
                    for name in &names {
                        if let Some(&dep_tid) =
                            target_id_by_key.get(&(key.as_path(), name.as_str()))
                        {
                            reverse_target_deps[dep_tid].push(src_tid);
                        }
                    }
                }
            }
        }
    }
    for deps in &mut reverse_target_deps {
        deps.sort_unstable();
        deps.dedup();
    }
    reverse_target_deps
}

fn build_swift_manifest_reverse_map<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
    all_files: &'a [PathBuf],
    swiftpm_owner: &FxHashMap<&'a Path, usize>,
) -> FxHashMap<&'a Path, Vec<&'a Path>> {
    let mut all_files_by_path: FxHashMap<&'a Path, &'a Path> = fx_map();
    let mut manifests_by_parent: FxHashMap<&'a Path, Vec<&'a Path>> = fx_map();
    for path in all_files {
        all_files_by_path.insert(path.as_path(), path.as_path());
        if crate::codebase::swift::is_swift_manifest_file(path) {
            if let Some(parent) = path.parent() {
                manifests_by_parent.entry(parent).or_default().push(path.as_path());
            }
        }
    }
    let mut reverse: FxHashMap<&'a Path, Vec<&'a Path>> = fx_map();
    let mut swiftpm_files_by_pkg: Vec<Vec<&'a Path>> = vec![Vec::new(); facts.packages.len()];
    for (&path, &pkg_idx) in swiftpm_owner {
        swiftpm_files_by_pkg[pkg_idx].push(path);
    }
    for (pkg_idx, package) in facts.packages.iter().enumerate() {
        let manifests: Vec<&'a Path> =
            crate::codebase::swift::visible_package_manifests(package, all_files)
                .into_iter()
                .filter_map(|manifest| all_files_by_path.get(manifest.as_path()).copied())
                .collect();
        if manifests.is_empty() {
            continue;
        }
        let pkg_files: Vec<&'a Path> = if package.xcode.is_some() {
            package
                .targets
                .values()
                .flat_map(|target| target.members.iter())
                .filter(|path| facts.files.contains_key(*path))
                .map(PathBuf::as_path)
                .collect()
        } else {
            swiftpm_files_by_pkg[pkg_idx].clone()
        };
        let resolved_path = package.package_root.join("Package.resolved");
        let resolved = all_files_by_path.get(resolved_path.as_path()).copied();
        for &manifest in &manifests {
            let dependents = reverse.entry(manifest).or_default();
            for &file in &pkg_files {
                if file != manifest {
                    dependents.push(file);
                }
            }
            if let Some(resolved_ref) = resolved {
                reverse.entry(resolved_ref).or_default().push(manifest);
            }
        }
        for local in &package.local_package_paths {
            let local_root =
                crate::codebase::ts_resolver::normalize_path(&package.package_root.join(local));
            if let Some(dep_manifests) = manifests_by_parent.get(local_root.as_path()) {
                for &dep in dep_manifests {
                    reverse.entry(dep).or_default().extend(pkg_files.iter().copied());
                }
            }
        }
    }
    reverse
}
