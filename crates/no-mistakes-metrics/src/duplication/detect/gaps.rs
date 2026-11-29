use cpd_core::detect::merge_gapped_clones;
use cpd_core::models::CpdClone;

pub(super) fn joined_candidates(clones: &[CpdClone], max_gap_lines: usize) -> Vec<CpdClone> {
    let mut ordered = clones.iter().collect::<Vec<_>>();
    ordered.sort_by_key(|&candidate| order_key(candidate));

    let mut joined = Vec::new();
    for (index, &first) in ordered.iter().enumerate() {
        let mut chain = first.clone();
        for &candidate in &ordered[index + 1..] {
            let mut pair = merge_gapped_clones(vec![chain, candidate.clone()], max_gap_lines);
            if pair.len() != 1 {
                break;
            }
            chain = pair.pop().expect("a merged pair has one candidate");
            joined.push(chain.clone());
        }
    }
    joined
}

fn order_key(candidate: &CpdClone) -> (&str, &str, &str, u32, u32) {
    (
        &candidate.format,
        &candidate.fragment_a.source_id,
        &candidate.fragment_b.source_id,
        candidate.fragment_a.range[0],
        candidate.fragment_b.range[0],
    )
}
