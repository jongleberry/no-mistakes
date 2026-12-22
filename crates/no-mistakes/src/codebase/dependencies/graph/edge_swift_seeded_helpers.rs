type SwiftHelperMaps<'a> = (
    FxHashMap<&'a Path, Vec<usize>>,
    FxHashMap<(usize, &'a str), Vec<&'a Path>>,
);

fn build_swift_helper_maps<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
) -> SwiftHelperMaps<'a> {
    let mut test_targets_by_file: FxHashMap<&'a Path, Vec<usize>> = fx_map();
    let mut helper_callers: FxHashMap<(usize, &'a str), Vec<&'a Path>> = fx_map();
    for (test_idx, target) in facts
        .packages
        .iter()
        .flat_map(|pkg| pkg.targets.values())
        .filter(|target| target.is_test)
        .enumerate()
    {
        for member in &target.members {
            let targets = test_targets_by_file.entry(member.as_path()).or_default();
            if !targets.contains(&test_idx) {
                targets.push(test_idx);
            }
            if let Some(file) = facts.files.get(member) {
                for call in &file.helper_calls {
                    helper_callers
                        .entry((test_idx, call.as_str()))
                        .or_default()
                        .push(file.path.as_path());
                }
            }
        }
    }
    (test_targets_by_file, helper_callers)
}

fn build_swift_route_reverse_map<'a>(
    root: &Path,
    facts: &'a crate::codebase::swift::SwiftFactMap,
    options: &GraphConfigOptions,
    owning_packages: &FxHashMap<&'a Path, Vec<usize>>,
) -> FxHashMap<&'a str, Vec<(&'a Path, Option<usize>)>> {
    let Some(globset) = options.project_route_globset.as_ref() else {
        return fx_map();
    };
    let mut route_callers: FxHashMap<&'a str, Vec<(&'a Path, Option<usize>)>> = fx_map();
    for file in facts.files.values() {
        let rel = file.path.strip_prefix(root).unwrap_or(&file.path);
        if !globset.is_match(no_mistakes_invocation::RepoPath::slash_os_display(rel)) {
            continue;
        }
        let owner_pkg = owning_packages
            .get(file.path.as_path())
            .and_then(|owners| owners.first().copied());
        for route in &file.routes {
            let short = route.handler.rsplit('.').next().unwrap_or(&route.handler);
            route_callers
                .entry(short)
                .or_default()
                .push((file.path.as_path(), owner_pkg));
        }
    }
    route_callers
}

fn collect_swift_package_candidates<'a>(
    index: &SwiftReverseIndex<'a>,
    curr: &'a Path,
    state: &SwiftSeededState<'a>,
    out: &mut Vec<(&'a Path, EdgeKind)>,
) {
    if let Some(dep_tids) = index.file_targets.get(curr) {
        for &dep_tid in dep_tids {
            for &src_tid in &index.reverse_target_deps[dep_tid] {
                if state.remaining_in_target[src_tid] == 0 {
                    continue;
                }
                for &from in &index.target_members[src_tid] {
                    if from != curr && !state.visited.contains(from) {
                        out.push((from, EdgeKind::SwiftPackageDependency));
                    }
                }
            }
        }
    }
    if let Some(dependents) = index.reverse_manifest_edges.get(curr) {
        for &from in dependents {
            if from != curr && !state.visited.contains(from) {
                out.push((from, EdgeKind::SwiftPackageDependency));
            }
        }
    }
}
