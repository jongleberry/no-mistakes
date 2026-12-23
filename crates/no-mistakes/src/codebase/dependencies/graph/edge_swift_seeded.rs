struct SwiftSeededState<'a> {
    visited: FxHashSet<&'a Path>,
    remaining_in_target: Vec<usize>,
    exhausted_decls: FxHashSet<&'a str>,
    exhausted_import_targets: FxHashSet<&'a str>,
}

fn collect_swift_seeded_edges<'a>(
    root: &Path,
    facts: &'a crate::codebase::swift::SwiftFactMap,
    all_files: &'a [PathBuf],
    config_options: &GraphConfigOptions,
    seeds: &SwiftReverseSeeds,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    if seeds.inputs.is_empty() && seeds.expansion.is_empty() {
        return;
    }
    let index = SwiftReverseIndex::build(root, facts, all_files, config_options);
    // Every seed — input or expansion — keeps its own traversal with its own
    // state. The plan reports one reason per input, so every input needs its
    // own complete reverse tree, and a shared traversal would drop the paths
    // of every input but the closest one. Expansion seeds (manifests,
    // lockfiles, HTTP clients) are never planner starts, but their edges still
    // carry the plan from a route bounce back into the Swift callers and
    // tests above them: a shared traversal marks every seed visited up front,
    // so an edge between two seeds, or from a file reached through one seed to
    // another seed, is never emitted and the plan silently drops the tests
    // behind it. The cost of one traversal per seed is bounded by the seed cap
    // in `swift_only_seeds`, past which the whole graph is kept instead.
    for seed in seeds.inputs.iter().chain(&seeds.expansion) {
        expand_swift_seeds(&index, std::slice::from_ref(seed), edges, interner);
    }
}

fn expand_swift_seeds<'a>(
    index: &SwiftReverseIndex<'a>,
    seeds: &'a [PathBuf],
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    if seeds.is_empty() {
        return;
    }
    let mut unique_seeds: Vec<&'a Path> = seeds.iter().map(PathBuf::as_path).collect();
    unique_seeds.sort_by_cached_key(|path| {
        no_mistakes_invocation::RepoPath::slash_portable_cow(path).into_owned()
    });
    unique_seeds.dedup();
    let mut state = SwiftSeededState {
        visited: fx_set(),
        remaining_in_target: index.target_members.iter().map(Vec::len).collect(),
        exhausted_decls: fx_set(),
        exhausted_import_targets: fx_set(),
    };
    let mut queue: VecDeque<&'a Path> = VecDeque::new();
    for &seed in &unique_seeds {
        if mark_swift_visited(index, seed, &mut state) {
            queue.push_back(seed);
        }
    }
    let mut candidates: Vec<(&'a Path, EdgeKind)> = Vec::new();
    while let Some(curr) = queue.pop_front() {
        candidates.clear();
        collect_swift_import_candidates(index, curr, &mut state, &mut candidates);
        collect_swift_decl_candidates(index, curr, &mut state, &mut candidates);
        collect_swift_package_candidates(index, curr, &state, &mut candidates);
        if candidates.is_empty() {
            continue;
        }
        candidates.sort_by(|(a, ka), (b, kb)| {
            no_mistakes_invocation::RepoPath::slash_portable_cow(a)
                .cmp(&no_mistakes_invocation::RepoPath::slash_portable_cow(b))
                .then_with(|| ka.sort_key().cmp(&kb.sort_key()))
        });
        candidates.dedup();
        let curr_node = NodeId::file_in(interner, curr);
        for &(from, kind) in &candidates {
            edges.push((NodeId::file_in(interner, from), curr_node.clone(), kind));
            if mark_swift_visited(index, from, &mut state) {
                queue.push_back(from);
            }
        }
    }
}

fn mark_swift_visited<'a>(
    index: &SwiftReverseIndex<'a>,
    path: &'a Path,
    state: &mut SwiftSeededState<'a>,
) -> bool {
    if !state.visited.insert(path) {
        return false;
    }
    if let Some(tids) = index.file_targets.get(path) {
        for &tid in tids {
            state.remaining_in_target[tid] = state.remaining_in_target[tid].saturating_sub(1);
        }
    }
    true
}

fn collect_swift_import_candidates<'a>(
    index: &SwiftReverseIndex<'a>,
    curr: &'a Path,
    state: &mut SwiftSeededState<'a>,
    out: &mut Vec<(&'a Path, EdgeKind)>,
) {
    let Some(target_names) = index.target_names_by_file.get(curr) else {
        return;
    };
    for &target_name in target_names {
        if state.exhausted_import_targets.contains(target_name) {
            continue;
        }
        let Some(importers) = index.importers_by_target_name.get(target_name) else {
            continue;
        };
        let mut any_unvisited = false;
        for &from in importers {
            if state.visited.contains(from) {
                continue;
            }
            any_unvisited = true;
            if from != curr && index.allowed_roots_contains(from, curr) {
                out.push((from, EdgeKind::SwiftImport));
            }
        }
        if !any_unvisited {
            state.exhausted_import_targets.insert(target_name);
        }
    }
}

fn collect_swift_decl_candidates<'a>(
    index: &SwiftReverseIndex<'a>,
    curr: &'a Path,
    state: &mut SwiftSeededState<'a>,
    out: &mut Vec<(&'a Path, EdgeKind)>,
) {
    let Some(decls) = index.decls_by_file.get(curr) else {
        return;
    };
    let test_tids = index.test_targets_by_file.get(curr).map(Vec::as_slice).unwrap_or(&[]);
    let target_root = index
        .owning_package(curr)
        .map(|idx| &index.facts.packages[idx].package_root);
    for &decl in decls {
        if !state.exhausted_decls.contains(decl) {
            if let Some(referrers) = index.referrers_by_decl.get(decl) {
                let mut any_unvisited = false;
                for &from in referrers {
                    if state.visited.contains(from) {
                        continue;
                    }
                    any_unvisited = true;
                    if from != curr
                        && index.allowed_roots_contains(from, curr)
                        && index.target_visible(from, curr)
                    {
                        out.push((from, EdgeKind::SwiftReference));
                    }
                }
                if !any_unvisited {
                    state.exhausted_decls.insert(decl);
                }
            }
        }
        for &test_tid in test_tids {
            if let Some(callers) = index.helper_callers.get(&(test_tid, decl)) {
                for &from in callers {
                    if from != curr && !state.visited.contains(from) {
                        out.push((from, EdgeKind::SwiftReference));
                    }
                }
            }
        }
        if let Some(route_callers) = index.route_callers_by_decl.get(decl) {
            for &(caller, owner_pkg) in route_callers {
                let same_pkg = owner_pkg.is_none()
                    || owner_pkg.map(|idx| &index.facts.packages[idx].package_root) == target_root;
                if caller != curr && !state.visited.contains(caller) && same_pkg {
                    out.push((caller, EdgeKind::RouteRef));
                }
            }
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "edge_swift_seeded_tests.rs"]
mod edge_swift_seeded_tests;
