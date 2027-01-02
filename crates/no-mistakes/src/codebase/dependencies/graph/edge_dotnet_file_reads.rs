fn collect_dotnet_file_read_edges(
    root: &Path,
    facts: &crate::codebase::dotnet::DotnetFactMap,
    resource_candidates: &[PathBuf],
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    if facts.files.is_empty() || resource_candidates.is_empty() {
        return;
    }
    let has_any = facts.files.values().any(|file| {
        !file.file_reads.direct_paths.is_empty()
            || !file.file_reads.helper_calls.is_empty()
            || !file.file_reads.helpers.is_empty()
    });
    if !has_any {
        return;
    }
    let index =
        native_resources::file_read_resolve::NativeFileReadIndex::new(root, resource_candidates);
    let visibility = DotnetEdgeVisibility::new(facts);
    let (mut resolved, by_name) = index_dotnet_helpers(facts, &visibility);
    resolve_cross_file_dotnet_helpers(&visibility, &mut resolved, &by_name);
    emit_dotnet_file_read_edges(facts, &visibility, &index, &resolved, &by_name, edges, interner);
}

type DotnetHelperEntry<'a> = (
    &'a Path,
    usize,
    crate::codebase::dotnet::csharp_file_reads::CSharpPathHelper,
);

fn index_dotnet_helpers<'a>(
    facts: &'a crate::codebase::dotnet::DotnetFactMap,
    visibility: &DotnetEdgeVisibility<'a>,
) -> (Vec<DotnetHelperEntry<'a>>, FxHashMap<String, Vec<usize>>) {
    let mut resolved = Vec::new();
    let mut by_name: FxHashMap<String, Vec<usize>> = fx_map();
    for file in facts.files.values() {
        let scope = visibility.scope(file);
        for helper in &file.file_reads.helpers {
            let idx = resolved.len();
            by_name.entry(helper.name.clone()).or_default().push(idx);
            resolved.push((file.path.as_path(), scope, helper.clone()));
        }
    }
    (resolved, by_name)
}

fn resolve_cross_file_dotnet_helpers(
    visibility: &DotnetEdgeVisibility<'_>,
    resolved: &mut [DotnetHelperEntry<'_>],
    by_name: &FxHashMap<String, Vec<usize>>,
) {
    use crate::codebase::dotnet::csharp_file_reads::resolve_delegate;
    for _ in 0..6 {
        let mut changed = false;
        let snapshot = resolved.to_vec();
        for (caller_path, caller_scope, helper) in resolved.iter_mut() {
            if helper.template.is_some() {
                continue;
            }
            let Some(delegate) = &helper.delegate else {
                continue;
            };
            let lookup = |call: &crate::codebase::dotnet::csharp_file_reads::HelperDelegate| {
                lookup_dotnet_helpers(visibility, *caller_scope, &snapshot, by_name, caller_path, call)
            };
            if let Some((template, reader)) = resolve_delegate(delegate, &lookup) {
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

fn emit_dotnet_file_read_edges(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    visibility: &DotnetEdgeVisibility<'_>,
    index: &native_resources::file_read_resolve::NativeFileReadIndex<'_>,
    resolved: &[DotnetHelperEntry<'_>],
    by_name: &FxHashMap<String, Vec<usize>>,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for file in facts.files.values() {
        let owner_root = file.project.as_deref().and_then(Path::parent);
        for segments in &file.file_reads.direct_paths {
            push_resolved_reads(index, &file.path, owner_root, segments, edges, interner);
        }
        let caller_scope = visibility.scope(file);
        for entry in &file.file_reads.helper_calls {
            let call = &entry.call;
            let Some(candidates) = by_name.get(&call.name) else {
                continue;
            };
            let chosen = select_dotnet_helpers(
                visibility,
                caller_scope,
                resolved,
                candidates,
                &file.path,
                call.receiver.as_deref(),
            );
            for idx in chosen {
                let helper = &resolved[idx].2;
                let Some((template, reader)) = helper.apply(call, &|nested| {
                    lookup_dotnet_helpers(visibility, caller_scope, resolved, by_name, &file.path, nested)
                }) else { continue };
                if reader || entry.inside_sink {
                    if let Some(segments) = template.as_literals() {
                        push_resolved_reads(index, &file.path, owner_root, &segments, edges, interner);
                    }
                }
            }
        }
    }
}

fn push_resolved_reads(
    index: &native_resources::file_read_resolve::NativeFileReadIndex<'_>,
    reader: &Path,
    owner_root: Option<&Path>,
    segments: &[String],
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    for target in index.resolve(reader, owner_root, segments) {
        if target != reader {
            edges.push((
                NodeId::file_in(interner, reader),
                NodeId::file_in(interner, target),
                EdgeKind::Resource,
            ));
        }
    }
}

fn lookup_dotnet_helpers<'a>(
    visibility: &DotnetEdgeVisibility<'_>,
    caller_scope: usize,
    resolved: &'a [DotnetHelperEntry<'_>],
    by_name: &FxHashMap<String, Vec<usize>>,
    caller: &Path,
    call: &crate::codebase::dotnet::csharp_file_reads::HelperDelegate,
) -> Vec<&'a crate::codebase::dotnet::csharp_file_reads::CSharpPathHelper> {
    let candidates = by_name.get(&call.name).map_or(&[][..], Vec::as_slice);
    select_dotnet_helpers(
        visibility, caller_scope, resolved, candidates, caller, call.receiver.as_deref(),
    ).into_iter().map(|idx| &resolved[idx].2).filter(|h| h.template.is_some()).collect()
}

fn select_dotnet_helpers(
    visibility: &DotnetEdgeVisibility<'_>,
    caller_scope: usize,
    resolved: &[DotnetHelperEntry<'_>],
    candidates: &[usize],
    caller: &Path,
    receiver: Option<&str>,
) -> Vec<usize> {
    let local: Vec<usize> = candidates
        .iter()
        .copied()
        .filter(|&idx| {
            let (cand_path, _, helper) = &resolved[idx];
            *cand_path == caller && receiver.is_none_or(|r| helper.owner.as_deref() == Some(r))
        })
        .collect();
    if !local.is_empty() {
        return local;
    }
    candidates
        .iter()
        .copied()
        .filter(|&idx| {
            let (cand_path, _, helper) = &resolved[idx];
            *cand_path != caller
                && receiver.is_none_or(|r| helper.owner.as_deref() == Some(r))
                && dotnet_helper_visible(visibility, caller_scope, cand_path)
        })
        .collect()
}

fn dotnet_helper_visible(
    visibility: &DotnetEdgeVisibility<'_>,
    caller_scope: usize,
    candidate: &Path,
) -> bool {
    visibility.visible_by_scope[caller_scope]
        .binary_search_by(|probe| (*probe).cmp(candidate))
        .is_ok()
}
