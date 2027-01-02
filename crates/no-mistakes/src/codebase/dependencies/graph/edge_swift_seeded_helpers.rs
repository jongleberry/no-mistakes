fn build_swift_helper_reverse_map<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
) -> FxHashMap<&'a Path, Vec<&'a Path>> {
    // The pairs come straight from the full builder's helper iteration
    // (`for_each_swift_helper_edge` in edge_swift_collect_imports.rs).
    let mut reverse: FxHashMap<&'a Path, Vec<&'a Path>> = fx_map();
    for_each_swift_helper_edge(facts, |from, to| {
        reverse.entry(to).or_default().push(from);
    });
    reverse
}

fn build_swift_route_reverse_map<'a>(
    root: &Path,
    facts: &'a crate::codebase::swift::SwiftFactMap,
    options: &GraphConfigOptions,
) -> FxHashMap<&'a Path, Vec<&'a Path>> {
    // The pairs come straight from the full builder's route iteration
    // (`for_each_swift_route_ref` in edge_swift_collect_manifests.rs), package
    // scope included; the reverse map only inverts them by target file.
    let mut by_target: FxHashMap<&'a Path, Vec<&'a Path>> = fx_map();
    for_each_swift_route_ref(root, facts, options, |route_file, target| {
        by_target.entry(target).or_default().push(route_file);
    });
    by_target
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

fn out_resources<'a>(
    readers: &[&'a Path],
    curr: &'a Path,
    state: &SwiftSeededState<'a>,
    out: &mut Vec<(&'a Path, EdgeKind)>,
) {
    for &from in readers {
        if from != curr && !state.visited.contains(from) {
            out.push((from, EdgeKind::Resource));
        }
    }
}
