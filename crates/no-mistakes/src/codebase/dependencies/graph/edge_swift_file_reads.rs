fn collect_swift_file_read_pairs<'a>(
    root: &'a Path,
    facts: &'a crate::codebase::swift::SwiftFactMap,
    resource_candidates: &'a [PathBuf],
) -> Vec<(&'a Path, &'a Path)> {
    if facts.files.is_empty() || resource_candidates.is_empty() {
        return Vec::new();
    }
    let has_any = facts.files.values().any(|file| {
        !file.file_reads.direct_paths.is_empty()
            || !file.file_reads.helper_calls.is_empty()
            || !file.file_reads.helpers.is_empty()
    });
    if !has_any {
        return Vec::new();
    }
    let index =
        native_resources::file_read_resolve::NativeFileReadIndex::new(root, resource_candidates);
    let scope = SwiftScope::new(facts);
    let (mut resolved, by_name) = index_swift_helpers(facts);
    resolve_cross_file_swift_helpers(&scope, &mut resolved, &by_name);
    let mut pairs = Vec::new();
    for file in facts.files.values() {
        let owner_root = swift_owning_package(facts, &file.path).map(|p| p.package_root.as_path());
        for segs in &file.file_reads.direct_paths {
            push_swift_read_pairs(&index, &file.path, owner_root, segs, &mut pairs);
        }
        for call in &file.file_reads.helper_calls {
            let Some(candidates) = by_name.get(call.name.as_str()) else {
                continue;
            };
            let chosen = select_swift_helpers(&scope, &resolved, candidates, &file.path);
            for idx in chosen {
                let helper = &resolved[idx].1;
                if !(helper.is_reader || call.inside_sink) {
                    continue;
                }
                if let Some(segs) = helper.apply(call).and_then(|t| t.segments()) {
                    push_swift_read_pairs(&index, &file.path, owner_root, &segs, &mut pairs);
                }
            }
        }
    }
    pairs.sort_unstable();
    pairs.dedup();
    pairs
}

type SwiftHelperEntry<'a> = (&'a Path, crate::codebase::swift::SwiftPathHelper);

fn index_swift_helpers<'a>(
    facts: &'a crate::codebase::swift::SwiftFactMap,
) -> (Vec<SwiftHelperEntry<'a>>, FxHashMap<&'a str, Vec<usize>>) {
    let mut resolved = Vec::new();
    let mut by_name: FxHashMap<&'a str, Vec<usize>> = fx_map();
    for file in facts.files.values() {
        for helper in &file.file_reads.helpers {
            let idx = resolved.len();
            by_name.entry(helper.name.as_str()).or_default().push(idx);
            resolved.push((file.path.as_path(), helper.clone()));
        }
    }
    (resolved, by_name)
}

fn resolve_cross_file_swift_helpers(
    scope: &SwiftScope<'_>,
    resolved: &mut [SwiftHelperEntry<'_>],
    by_name: &FxHashMap<&str, Vec<usize>>,
) {
    for _ in 0..6 {
        let mut changed = false;
        let snapshot = resolved.to_vec();
        for (caller_path, helper) in resolved.iter_mut() {
            if helper.template.is_some() {
                continue;
            }
            let Some(call) = &helper.delegate else {
                continue;
            };
            let Some(candidates) = by_name.get(call.name.as_str()) else {
                continue;
            };
            let visible = select_swift_helpers(scope, &snapshot, candidates, caller_path);
            if let Some((template, reader)) = visible.into_iter().find_map(|idx| {
                let target = &snapshot[idx].1;
                Some((target.apply(call)?, target.is_reader))
            }) {
                helper.template = Some(template);
                helper.is_reader |= reader;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

fn swift_helper_visible(scope: &SwiftScope<'_>, caller: &Path, candidate: &Path) -> bool {
    scope.allows(caller, candidate) && scope.target_visible(caller, candidate)
}

fn select_swift_helpers(
    scope: &SwiftScope<'_>,
    resolved: &[SwiftHelperEntry<'_>],
    candidates: &[usize],
    caller: &Path,
) -> Vec<usize> {
    let local: Vec<usize> = candidates
        .iter()
        .copied()
        .filter(|&idx| resolved[idx].0 == caller)
        .collect();
    if !local.is_empty() {
        return local;
    }
    candidates
        .iter()
        .copied()
        .filter(|&idx| {
            resolved[idx].0 != caller && swift_helper_visible(scope, caller, resolved[idx].0)
        })
        .collect()
}

fn push_swift_read_pairs<'a>(
    index: &native_resources::file_read_resolve::NativeFileReadIndex<'a>,
    reader: &'a Path,
    owner_root: Option<&Path>,
    segs: &[String],
    pairs: &mut Vec<(&'a Path, &'a Path)>,
) {
    for target in index.resolve(reader, owner_root, segs) {
        if target != reader {
            pairs.push((reader, target));
        }
    }
}

fn collect_swift_file_read_edges(
    root: &Path,
    facts: &crate::codebase::swift::SwiftFactMap,
    resource_candidates: &[PathBuf],
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for (reader, target) in collect_swift_file_read_pairs(root, facts, resource_candidates) {
        edges.push((
            NodeId::file_in(interner, reader),
            NodeId::file_in(interner, target),
            EdgeKind::Resource,
        ));
    }
}

fn build_swift_resource_reverse_map<'a>(
    root: &'a Path,
    facts: &'a crate::codebase::swift::SwiftFactMap,
    resource_candidates: &'a [PathBuf],
) -> FxHashMap<&'a Path, Vec<&'a Path>> {
    let mut reverse: FxHashMap<&'a Path, Vec<&'a Path>> = fx_map();
    for (reader, target) in collect_swift_file_read_pairs(root, facts, resource_candidates) {
        reverse.entry(target).or_default().push(reader);
    }
    reverse
}
