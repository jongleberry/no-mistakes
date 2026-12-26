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
    for seed in seeds {
        if used.contains(&seed.test_file) {
            if let Some(existing) =
                selected.get_mut(&crate::config::resolve(root, Path::new(&seed.test_file)))
            {
                merge_seed(existing, seed);
            }
            continue;
        }
        if let Some(existing) = candidates
            .iter_mut()
            .find(|candidate| candidate.test_file == seed.test_file)
        {
            merge_seed(existing, seed);
        } else {
            candidates.push(seed.clone());
        }
    }
}
