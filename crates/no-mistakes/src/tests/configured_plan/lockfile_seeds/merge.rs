use super::{merge_selected, BTreeMap, HashSet, Path, PathBuf, SelectedTest};

// A graph path covers all owners. Two possible project paths cover their union.
pub(super) fn merge_seed(existing: &mut SelectedTest, seed: &SelectedTest) {
    let all_owners = existing.targets.is_empty() || seed.targets.is_empty();
    merge_selected(existing, seed);
    if all_owners {
        existing.targets.clear();
    }
}

pub(in crate::tests::configured_plan) fn merge_lockfile_seed_candidates(
    root: &Path,
    seeds: &[SelectedTest],
    candidates: &mut Vec<SelectedTest>,
    used: &HashSet<String>,
    selected: &mut BTreeMap<PathBuf, SelectedTest>,
) {
    let mut positions: std::collections::HashMap<_, _> = candidates
        .iter()
        .enumerate()
        .rev()
        .map(|(i, candidate)| (candidate.test_file.clone(), i))
        .collect();
    for seed in seeds {
        if used.contains(&seed.test_file) {
            if let Some(existing) =
                selected.get_mut(&crate::config::resolve(root, Path::new(&seed.test_file)))
            {
                merge_seed(existing, seed);
            }
            continue;
        }
        if let Some(&position) = positions.get(&seed.test_file) {
            merge_seed(&mut candidates[position], seed);
        } else {
            positions.insert(seed.test_file.clone(), candidates.len());
            candidates.push(seed.clone());
        }
    }
}

// During collection the entire batch is deduplicated once, in insertion order.
pub(super) fn append_seed(existing: &mut SelectedTest, seed: &mut SelectedTest) {
    let all_owners = existing.targets.is_empty() || seed.targets.is_empty();
    existing.append_evidence(seed);
    if all_owners {
        existing.targets.clear();
    }
}
