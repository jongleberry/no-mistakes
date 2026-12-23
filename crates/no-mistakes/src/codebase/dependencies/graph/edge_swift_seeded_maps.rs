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
) -> FxHashMap<&'a Path, Vec<&'a Path>> {
    // The pairs come straight from the full builder's manifest iteration
    // (`for_each_swift_manifest_edge` in edge_swift_collect_manifests.rs);
    // the reverse map only inverts them.
    let mut reverse: FxHashMap<&'a Path, Vec<&'a Path>> = fx_map();
    for_each_swift_manifest_edge(facts, all_files, |from, to| {
        reverse.entry(to).or_default().push(from);
    });
    reverse
}
