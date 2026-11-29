use cpd_core::detect::merge_gapped_clones;
use cpd_core::models::CpdClone;
#[cfg(test)]
mod tests;

pub(super) fn joined_candidates(clones: &[CpdClone], max_gap_lines: usize) -> Vec<CpdClone> {
    let mut ordered = clones.iter().collect::<Vec<_>>();
    ordered.sort_by_key(|&candidate| {
        (
            pair_key(candidate),
            candidate.fragment_a.range[0],
            candidate.fragment_b.range[0],
        )
    });

    let mut joined = Vec::new();
    for (index, &first) in ordered.iter().enumerate() {
        let mut chain = first.clone();
        for &candidate in &ordered[index + 1..] {
            let gap_a = candidate
                .fragment_a
                .start
                .line
                .saturating_sub(chain.fragment_a.end.line.saturating_add(1));
            if pair_key(candidate) != pair_key(first) || gap_a as usize > max_gap_lines {
                break;
            }
            let mut pair =
                merge_gapped_clones(vec![chain.clone(), candidate.clone()], max_gap_lines);
            if pair.len() == 1 {
                chain = pair.pop().expect("a merged pair has one candidate");
                joined.push(chain.clone());
            }
        }
    }
    joined
}

fn pair_key(candidate: &CpdClone) -> (&str, &str, &str) {
    (
        &candidate.format,
        &candidate.fragment_a.source_id,
        &candidate.fragment_b.source_id,
    )
}
