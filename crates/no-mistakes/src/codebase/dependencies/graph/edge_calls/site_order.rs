// Keep the stable order of equal occurrences without allocating a sort buffer
// of full call sites. Only the final permutation moves their owned payloads.
fn sort_resolved_call_sites(sites: &mut [ResolvedCallSite]) {
    if sites.is_sorted_by(|a, b| compare_call_sites(a, b).is_le()) {
        return;
    }
    let mut order: Vec<_> = (0..sites.len()).collect();
    order.sort_by(|&a, &b| compare_call_sites(&sites[a], &sites[b]));
    // order[destination] is its source. Mark each visited slot as fixed while
    // following its cycle, so no second permutation or visited set is needed.
    for start in 0..order.len() {
        let mut slot = start;
        loop {
            let source = std::mem::replace(&mut order[slot], slot);
            if source == start {
                break;
            }
            sites.swap(slot, source);
            #[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
            tests::record_call_site_swap();
            slot = source;
        }
    }
}

fn compare_call_sites(left: &ResolvedCallSite, right: &ResolvedCallSite) -> std::cmp::Ordering {
    // Identical file spellings are common within each file's run. Distinct
    // spellings still require Path ordering, including component equality.
    let file_order = if left.file.as_os_str() == right.file.as_os_str() {
        std::cmp::Ordering::Equal
    } else {
        left.file.cmp(&right.file)
    };
    file_order.then_with(|| {
        (left.offset, left.line, &left.caller, &left.source_callee).cmp(&(
            right.offset,
            right.line,
            &right.caller,
            &right.source_callee,
        ))
    })
}
