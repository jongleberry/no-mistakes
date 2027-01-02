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
