fn complete_single_dispatch_target(site: &ResolvedCallSite) -> bool {
    let known_node_count = site.target_nodes().count();
    let nodeless_target_count = site
        .targets()
        .filter(|candidate| candidate.node.is_none())
        .count();
    known_node_count + nodeless_target_count == 1 && !site.has_unknown_target()
}

fn update_foreign_proof(
    foreign_params: &mut ForeignProvenParams,
    single_target: bool,
    target_key: Option<(PathBuf, CallableId)>,
    idx: usize,
    caller_key: (PathBuf, CallableId, usize),
) -> bool {
    let foreign_proof =
        single_target
            .then_some(target_key)
            .flatten()
            .is_some_and(|(target_file, target_owner)| {
                foreign_params.contains(&(target_file, target_owner, idx))
            });
    if foreign_proof {
        foreign_params.insert(caller_key)
    } else {
        false
    }
}

fn update_proof(
    proven_params: &mut ProvenParams,
    single_target: bool,
    target_key: Option<(PathBuf, CallableId)>,
    idx: usize,
    caller_key: (PathBuf, CallableId, usize),
) -> bool {
    let proof =
        single_target
            .then_some(target_key)
            .flatten()
            .and_then(|(target_file, target_owner)| {
                proven_params
                    .get(&(target_file, target_owner, idx))
                    .cloned()
            });
    let Some((proof_name, transaction)) = proof else {
        return false;
    };
    match proven_params.get_mut(&caller_key) {
        Some((_, existing)) if *existing && !transaction => {
            *existing = false;
            true
        }
        Some(_) => false,
        None => {
            proven_params.insert(caller_key, (proof_name, transaction));
            true
        }
    }
}
