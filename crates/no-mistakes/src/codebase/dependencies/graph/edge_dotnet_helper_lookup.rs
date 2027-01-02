fn lookup_dotnet_helpers<'a>(
    visibility: &DotnetEdgeVisibility<'_>,
    caller_scope: usize,
    resolved: &'a [DotnetHelperEntry<'_>],
    by_name: &FxHashMap<String, Vec<usize>>,
    caller: &Path,
    call: &crate::codebase::dotnet::csharp_file_reads::HelperDelegate,
) -> Vec<&'a crate::codebase::dotnet::csharp_file_reads::CSharpPathHelper> {
    select_dotnet_helpers(
        visibility,
        caller_scope,
        resolved,
        by_name.get(&call.name).map_or(&[], Vec::as_slice),
        caller,
        call.receiver.as_deref(),
    )
    .into_iter()
    .map(|idx| &resolved[idx].2)
    .filter(|h| h.template.is_some())
    .collect()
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
